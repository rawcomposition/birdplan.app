use std::path::Path;
use std::time::Duration;

use sqlx::migrate::Migrator;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{Connection, Sqlite, SqliteConnection, Transaction};

use crate::error::AppResult;

pub static MIGRATOR: Migrator = sqlx::migrate!();

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CONNECTIONS: u32 = 8;
const CLEANUP_INTERVAL: Duration = Duration::from_secs(10 * 60);

fn connect_options(path: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(BUSY_TIMEOUT)
}

pub async fn migrate(path: &Path) -> AppResult<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = SqliteConnection::connect_with(
        &connect_options(path)
            .create_if_missing(true)
            .foreign_keys(false),
    )
    .await?;
    run_migrations(&mut conn).await?;
    conn.close().await?;
    Ok(())
}

pub async fn run_migrations(conn: &mut SqliteConnection) -> AppResult<()> {
    let applied_before = applied_migrations(conn).await;
    MIGRATOR.run(&mut *conn).await?;
    let migrated = applied_migrations(conn).await != applied_before;
    let violations: Vec<(String, Option<i64>, String, i64)> =
        sqlx::query_as("PRAGMA foreign_key_check")
            .fetch_all(&mut *conn)
            .await?;
    if let Some((table, rowid, parent, _)) = violations.first() {
        let message = format!(
            "Foreign key check failed: {} violation(s), first in {table} rowid {rowid:?} referencing {parent}",
            violations.len()
        );
        if migrated {
            return Err(crate::error::AppError::internal(message));
        }
        tracing::error!("{message}");
    }
    Ok(())
}

async fn applied_migrations(conn: &mut SqliteConnection) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
        .fetch_one(conn)
        .await
        .unwrap_or(0)
}

pub async fn open_pool(path: &Path) -> AppResult<SqlitePool> {
    let pool = SqlitePoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .connect_with(connect_options(path).foreign_keys(true))
        .await?;
    Ok(pool)
}

pub async fn immediate(pool: &SqlitePool) -> Result<Transaction<'static, Sqlite>, sqlx::Error> {
    pool.begin_with("BEGIN IMMEDIATE").await
}

pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .is_some_and(|db| db.is_unique_violation())
}

pub fn json_list<T: serde::Serialize>(values: &[T]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".into())
}

pub async fn delete_expired(pool: &SqlitePool) -> AppResult<u64> {
    let now = crate::time::now();
    let mut deleted = 0;
    deleted += sqlx::query!("DELETE FROM sessions WHERE expires_at <= ?", now)
        .execute(pool)
        .await?
        .rows_affected();
    deleted += sqlx::query!("DELETE FROM otp_codes WHERE expires_at <= ?", now)
        .execute(pool)
        .await?
        .rows_affected();
    deleted += sqlx::query!("DELETE FROM magic_links WHERE expires_at <= ?", now)
        .execute(pool)
        .await?
        .rows_affected();
    deleted += sqlx::query!("DELETE FROM rate_limits WHERE expires_at <= ?", now)
        .execute(pool)
        .await?
        .rows_affected();
    Ok(deleted)
}

pub fn spawn_cleanup(pool: SqlitePool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(CLEANUP_INTERVAL);
        loop {
            interval.tick().await;
            if pool.is_closed() {
                break;
            }
            match delete_expired(&pool).await {
                Ok(0) => {}
                Ok(count) => tracing::info!("Deleted {count} expired rows"),
                Err(err) => tracing::error!("Failed to delete expired rows: {err}"),
            }
        }
    });
}

#[cfg(test)]
pub async fn test_pool() -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .in_memory(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    run_migrations(&mut conn).await.unwrap();
    drop(conn);
    pool
}
