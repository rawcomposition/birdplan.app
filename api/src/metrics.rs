use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use chrono::Duration as ChronoDuration;
use sqlx::SqlitePool;
use sysinfo::{Disks, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::time;

const SAMPLE_INTERVAL: Duration = Duration::from_secs(60);
pub const RETENTION_DAYS: i64 = 30;

static STARTED_AT: OnceLock<String> = OnceLock::new();
static CPU_COUNT: OnceLock<i64> = OnceLock::new();

pub fn started_at() -> &'static str {
    STARTED_AT.get_or_init(time::now)
}

pub fn cpu_count() -> i64 {
    *CPU_COUNT
        .get_or_init(|| std::thread::available_parallelism().map_or(1, |count| count.get() as i64))
}

pub fn wal_path(database_path: &Path) -> PathBuf {
    let mut path = OsString::from(database_path);
    path.push("-wal");
    PathBuf::from(path)
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

pub fn database_file_sizes(database_path: &Path) -> (u64, u64) {
    (
        file_size(database_path),
        file_size(&wal_path(database_path)),
    )
}

struct Sample {
    cpu_percent: f64,
    process_cpu_percent: f64,
    load_1m: Option<f64>,
    memory_used_bytes: i64,
    memory_total_bytes: i64,
    process_memory_bytes: i64,
    disk_used_bytes: Option<i64>,
    disk_total_bytes: Option<i64>,
    database_bytes: i64,
    network_rx_bytes_per_sec: f64,
    network_tx_bytes_per_sec: f64,
}

struct Sampler {
    system: System,
    disks: Option<Disks>,
    networks: Option<Networks>,
    pid: Option<Pid>,
    database_path: PathBuf,
    refreshed_at: Instant,
}

impl Sampler {
    fn new(database_path: &Path) -> Result<Self, sysinfo::Error> {
        let mut sampler = Self {
            system: System::new()?,
            disks: Disks::new_with_refreshed_list().ok(),
            networks: Networks::new_with_refreshed_list().ok(),
            pid: sysinfo::get_current_pid().ok(),
            database_path: database_path
                .canonicalize()
                .unwrap_or_else(|_| database_path.to_path_buf()),
            refreshed_at: Instant::now(),
        };
        sampler.refresh();
        let _ = CPU_COUNT.set(sampler.system.cpus().len().max(1) as i64);
        Ok(sampler)
    }

    fn refresh(&mut self) -> Duration {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        if let Some(pid) = self.pid {
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                false,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
        }
        if let Some(disks) = &mut self.disks {
            disks.refresh(true);
        }
        if let Some(networks) = &mut self.networks {
            networks.refresh(true);
        }
        let elapsed = self.refreshed_at.elapsed();
        self.refreshed_at = Instant::now();
        elapsed
    }

    fn disk_usage(&self) -> Option<(i64, i64)> {
        self.disks
            .as_ref()?
            .into_iter()
            .filter(|disk| self.database_path.starts_with(disk.mount_point()))
            .max_by_key(|disk| disk.mount_point().as_os_str().len())
            .map(|disk| {
                let total = disk.total_space();
                (
                    total.saturating_sub(disk.available_space()) as i64,
                    total as i64,
                )
            })
    }

    fn network_rates(&self, elapsed: Duration) -> (f64, f64) {
        let seconds = elapsed.as_secs_f64().max(1.0);
        let (received, transmitted) = self
            .networks
            .as_ref()
            .into_iter()
            .flat_map(|networks| networks.iter())
            .filter(|(name, _)| !matches!(name.to_str(), Some("lo" | "lo0")))
            .fold((0u64, 0u64), |(rx, tx), (_, data)| {
                (rx + data.received(), tx + data.transmitted())
            });
        (received as f64 / seconds, transmitted as f64 / seconds)
    }

    fn sample(&mut self) -> Sample {
        let elapsed = self.refresh();
        let cpus = cpu_count() as f64;
        let process = self.pid.and_then(|pid| self.system.process(pid));
        let disk = self.disk_usage();
        let (database_bytes, wal_bytes) = database_file_sizes(&self.database_path);
        let (network_rx_bytes_per_sec, network_tx_bytes_per_sec) = self.network_rates(elapsed);
        Sample {
            cpu_percent: f64::from(self.system.global_cpu_usage()),
            process_cpu_percent: process.map_or(0.0, |p| f64::from(p.cpu_usage()) / cpus),
            load_1m: System::load_average().ok().map(|load| load.one),
            memory_used_bytes: self.system.used_memory() as i64,
            memory_total_bytes: self.system.total_memory() as i64,
            process_memory_bytes: process.map_or(0, |p| p.memory() as i64),
            disk_used_bytes: disk.map(|(used, _)| used),
            disk_total_bytes: disk.map(|(_, total)| total),
            database_bytes: (database_bytes + wal_bytes) as i64,
            network_rx_bytes_per_sec,
            network_tx_bytes_per_sec,
        }
    }
}

async fn store(pool: &SqlitePool, sample: Sample) -> Result<(), sqlx::Error> {
    let now = time::now();
    sqlx::query!(
        "INSERT OR REPLACE INTO system_samples (
            sampled_at, cpu_percent, process_cpu_percent, load_1m, memory_used_bytes,
            memory_total_bytes, process_memory_bytes, disk_used_bytes, disk_total_bytes,
            database_bytes, network_rx_bytes_per_sec, network_tx_bytes_per_sec
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        now,
        sample.cpu_percent,
        sample.process_cpu_percent,
        sample.load_1m,
        sample.memory_used_bytes,
        sample.memory_total_bytes,
        sample.process_memory_bytes,
        sample.disk_used_bytes,
        sample.disk_total_bytes,
        sample.database_bytes,
        sample.network_rx_bytes_per_sec,
        sample.network_tx_bytes_per_sec
    )
    .execute(pool)
    .await?;
    let cutoff = time::from_now(-ChronoDuration::days(RETENTION_DAYS));
    sqlx::query!("DELETE FROM system_samples WHERE sampled_at < ?", cutoff)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn spawn_sampler(pool: SqlitePool, database_path: &Path) {
    started_at();
    let mut sampler = match Sampler::new(database_path) {
        Ok(sampler) => sampler,
        Err(err) => {
            tracing::error!("System metrics are unavailable: {err}");
            return;
        }
    };
    tokio::spawn(async move {
        let mut interval = tokio::time::interval_at(
            tokio::time::Instant::now() + SAMPLE_INTERVAL,
            SAMPLE_INTERVAL,
        );
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if pool.is_closed() {
                break;
            }
            let sampled = tokio::task::spawn_blocking(move || {
                let sample = sampler.sample();
                (sampler, sample)
            })
            .await;
            let sample = match sampled {
                Ok((returned, sample)) => {
                    sampler = returned;
                    sample
                }
                Err(err) => {
                    tracing::error!("System sampler stopped: {err}");
                    break;
                }
            };
            if let Err(err) = store(&pool, sample).await {
                tracing::error!("Failed to store system sample: {err}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stores_a_sample() {
        let db = crate::db::test_pool().await;
        let mut sampler = Sampler::new(Path::new("data/missing.db")).unwrap();
        store(&db, sampler.sample()).await.unwrap();
        let (count, memory_total): (i64, i64) =
            sqlx::query_as("SELECT COUNT(*), MAX(memory_total_bytes) FROM system_samples")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(count, 1);
        assert!(memory_total > 0);
    }
}
