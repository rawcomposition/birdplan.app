use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::config::rate_limits;
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, parse_json, query_param};
use crate::log::{LogInput, log_event};
use crate::magic_link::issue_magic_link;
use crate::metrics;
use crate::state::SharedState;
use crate::time;
use crate::users::{find_or_create_user_by_email, is_valid_email, normalize_email};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(dashboard))
        .route("/system", get(system))
        .route("/users/{user_id}/magic-link", post(user_magic_link))
        .route("/magic-link", post(email_magic_link))
}

struct Requester {
    id: String,
    email: String,
}

async fn require_admin(state: &SharedState, user_id: &str) -> AppResult<Requester> {
    let requester = sqlx::query!(
        "SELECT id, email, is_admin FROM users WHERE id = ?",
        user_id
    )
    .fetch_optional(&state.db)
    .await?
    .filter(|row| row.is_admin)
    .ok_or_else(AppError::forbidden)?;
    Ok(Requester {
        id: requester.id,
        email: requester.email,
    })
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GenerateMagicLinkResponse {
    pub url: String,
    pub expires_at: String,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub is_new_user: Option<bool>,
}

async fn build_magic_link(
    state: &SharedState,
    ip: &str,
    user_id: &str,
    email: &str,
    admin: &Requester,
    is_new_user: Option<bool>,
) -> AppResult<GenerateMagicLinkResponse> {
    let link = issue_magic_link(&state.db, user_id, Some(&admin.id)).await?;
    let url = format!("{}/magic/{}", state.config.frontend_url, link.token);

    let mut data = Map::new();
    data.insert("byUserId".into(), json!(admin.id));
    data.insert("byEmail".into(), json!(admin.email));
    if let Some(is_new_user) = is_new_user {
        data.insert("isNewUser".into(), json!(is_new_user));
    }
    log_event(
        &state.db,
        LogInput {
            kind: "magic_link_generated",
            user_id: Some(user_id),
            email: Some(email),
            ip: Some(ip),
            data: Some(Value::Object(data)),
        },
    )
    .await;

    Ok(GenerateMagicLinkResponse {
        url,
        expires_at: link.expires_at,
        email: email.to_string(),
        is_new_user,
    })
}

fn resolve_local(naive: NaiveDateTime) -> DateTime<Utc> {
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| {
            Local
                .from_local_datetime(&(naive + Duration::hours(1)))
                .earliest()
        })
        .map(|at| at.with_timezone(&Utc))
        .unwrap_or_else(|| naive.and_utc())
}

fn days_ago(now: DateTime<Local>, days: i64) -> DateTime<Utc> {
    resolve_local(now.naive_local() - Duration::days(days))
}

fn months_ago(now: DateTime<Local>, months: i32) -> DateTime<Utc> {
    let naive = now.naive_local();
    let total = naive.year() * 12 + naive.month0() as i32 - months;
    let first = NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1)
        .unwrap_or(naive.date());
    let date = first + Duration::days(i64::from(naive.day()) - 1);
    resolve_local(date.and_time(naive.time()))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminUserStats {
    pub total: i64,
    pub active30d: i64,
    pub active6mo: i64,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminTripStats {
    pub total: i64,
    pub created30d: i64,
    pub created6mo: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AdminStats {
    pub users: AdminUserStats,
    pub trips: AdminTripStats,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminDashboardUser {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub photo_url: Option<String>,
    pub created_at: String,
    pub last_active_at: Option<String>,
    pub last_authenticated_at: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminDashboardLog {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub email: Option<String>,
    pub user_id: Option<String>,
    pub ip: Option<String>,
    #[ts(type = "Record<string, unknown> | null")]
    pub data: Option<Value>,
    pub created_at: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AdminDashboard {
    pub stats: AdminStats,
    pub users: Vec<AdminDashboardUser>,
    pub logs: Vec<AdminDashboardLog>,
}

async fn dashboard(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<AdminDashboard>> {
    require_admin(&state, &session.user_id).await?;

    let now = Local::now();
    let thirty_days_ago = time::format(days_ago(now, 30));
    let six_months_ago = time::format(months_ago(now, 6));

    let user_stats = sqlx::query!(
        r#"SELECT
            COUNT(*) AS "total!: i64",
            COUNT(CASE WHEN last_active_at >= ?1 THEN 1 END) AS "active30d!: i64",
            COUNT(CASE WHEN last_active_at >= ?2 THEN 1 END) AS "active6mo!: i64"
        FROM users"#,
        thirty_days_ago,
        six_months_ago
    )
    .fetch_one(&state.db)
    .await?;
    let trip_stats = sqlx::query!(
        r#"SELECT
            COUNT(*) AS "total!: i64",
            COUNT(CASE WHEN created_at >= ?1 THEN 1 END) AS "created30d!: i64",
            COUNT(CASE WHEN created_at >= ?2 THEN 1 END) AS "created6mo!: i64"
        FROM trips"#,
        thirty_days_ago,
        six_months_ago
    )
    .fetch_one(&state.db)
    .await?;

    let users = sqlx::query!(
        "SELECT id, name, email, photo_file, photo_url, created_at, last_active_at,
            last_authenticated_at
        FROM users ORDER BY created_at, rowid"
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|user| AdminDashboardUser {
        photo_url: state
            .storage
            .photo_url(user.photo_file.as_deref(), user.photo_url.as_deref()),
        id: user.id,
        name: user.name,
        email: user.email,
        created_at: user.created_at,
        last_active_at: user.last_active_at,
        last_authenticated_at: user.last_authenticated_at,
    })
    .collect();

    let logs = sqlx::query!(
        r#"SELECT id, type AS kind, email, user_id, ip, data AS "data: SqlJson<Value>", created_at
        FROM logs ORDER BY created_at DESC, rowid DESC LIMIT 200"#
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|log| AdminDashboardLog {
        id: log.id,
        kind: log.kind,
        email: log.email,
        user_id: log.user_id,
        ip: log.ip,
        data: log.data.map(|data| data.0),
        created_at: log.created_at,
    })
    .collect();

    Ok(Json(AdminDashboard {
        stats: AdminStats {
            users: AdminUserStats {
                total: user_stats.total,
                active30d: user_stats.active30d,
                active6mo: user_stats.active6mo,
            },
            trips: AdminTripStats {
                total: trip_stats.total,
                created30d: trip_stats.created30d,
                created6mo: trip_stats.created6mo,
            },
        },
        users,
        logs,
    }))
}

const RATE_LIMIT_ROWS: usize = 20;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminSystemSample {
    pub at: String,
    pub cpu_percent: f64,
    pub cpu_peak_percent: f64,
    pub process_cpu_percent: f64,
    pub load_average: Option<f64>,
    pub memory_used_bytes: i64,
    pub memory_total_bytes: i64,
    pub process_memory_bytes: i64,
    pub disk_used_bytes: Option<i64>,
    pub disk_total_bytes: Option<i64>,
    pub database_bytes: i64,
    pub network_rx_bytes_per_sec: f64,
    pub network_tx_bytes_per_sec: f64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AdminSystemTable {
    pub name: String,
    pub rows: i64,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminSystemDatabase {
    pub size_bytes: i64,
    pub wal_bytes: i64,
    pub tables: Vec<AdminSystemTable>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminRateLimit {
    pub action: String,
    pub scope_type: String,
    pub scope_value: String,
    pub count: i64,
    pub limit: Option<i64>,
    pub window_ms: i64,
    pub expires_at: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdminSystem {
    pub started_at: String,
    pub cpu_count: i64,
    pub from: String,
    pub to: String,
    pub bucket_seconds: i64,
    pub retention_days: i64,
    pub latest: Option<AdminSystemSample>,
    pub samples: Vec<AdminSystemSample>,
    pub database: AdminSystemDatabase,
    pub rate_limits: Vec<AdminRateLimit>,
}

fn system_range(range: Option<&str>) -> (Duration, i64) {
    match range {
        Some("1h") => (Duration::hours(1), 60),
        Some("7d") => (Duration::days(7), 30 * 60),
        Some("30d") => (Duration::days(30), 2 * 60 * 60),
        _ => (Duration::hours(24), 5 * 60),
    }
}

async fn system(
    State(state): State<SharedState>,
    Auth(session): Auth,
    RawQuery(query): RawQuery,
) -> AppResult<Json<AdminSystem>> {
    require_admin(&state, &session.user_id).await?;

    let (span, bucket_seconds) = system_range(query_param(query.as_deref(), "range").as_deref());
    let now = Utc::now();
    let from = time::format(now - span);
    let to = time::format(now);

    let samples = sqlx::query_as!(
        AdminSystemSample,
        r#"SELECT
            strftime('%Y-%m-%dT%H:%M:%fZ', (unixepoch(sampled_at) / ?1) * ?1, 'unixepoch') AS "at!: String",
            AVG(cpu_percent) AS "cpu_percent!: f64",
            MAX(cpu_percent) AS "cpu_peak_percent!: f64",
            AVG(process_cpu_percent) AS "process_cpu_percent!: f64",
            AVG(load_1m) AS "load_average: f64",
            CAST(AVG(memory_used_bytes) AS INTEGER) AS "memory_used_bytes!: i64",
            MAX(memory_total_bytes) AS "memory_total_bytes!: i64",
            CAST(AVG(process_memory_bytes) AS INTEGER) AS "process_memory_bytes!: i64",
            CAST(AVG(disk_used_bytes) AS INTEGER) AS "disk_used_bytes: i64",
            MAX(disk_total_bytes) AS "disk_total_bytes: i64",
            CAST(AVG(database_bytes) AS INTEGER) AS "database_bytes!: i64",
            AVG(network_rx_bytes_per_sec) AS "network_rx_bytes_per_sec!: f64",
            AVG(network_tx_bytes_per_sec) AS "network_tx_bytes_per_sec!: f64"
        FROM system_samples
        WHERE sampled_at >= ?2
        GROUP BY unixepoch(sampled_at) / ?1
        ORDER BY unixepoch(sampled_at) / ?1"#,
        bucket_seconds,
        from
    )
    .fetch_all(&state.db)
    .await?;

    let latest = sqlx::query_as!(
        AdminSystemSample,
        r#"SELECT
            sampled_at AS at,
            cpu_percent,
            cpu_percent AS cpu_peak_percent,
            process_cpu_percent,
            load_1m AS load_average,
            memory_used_bytes,
            memory_total_bytes,
            process_memory_bytes,
            disk_used_bytes,
            disk_total_bytes,
            database_bytes,
            network_rx_bytes_per_sec,
            network_tx_bytes_per_sec
        FROM system_samples ORDER BY sampled_at DESC LIMIT 1"#
    )
    .fetch_optional(&state.db)
    .await?;

    let tables = sqlx::query_as!(
        AdminSystemTable,
        r#"SELECT 'users' AS "name!: String", COUNT(*) AS "rows!: i64" FROM users
        UNION ALL SELECT 'sessions', COUNT(*) FROM sessions
        UNION ALL SELECT 'trips', COUNT(*) FROM trips
        UNION ALL SELECT 'trip_hotspots', COUNT(*) FROM trip_hotspots
        UNION ALL SELECT 'trip_markers', COUNT(*) FROM trip_markers
        UNION ALL SELECT 'participants', COUNT(*) FROM participants
        UNION ALL SELECT 'saved_hotspots', COUNT(*) FROM saved_hotspots
        UNION ALL SELECT 'hotspot_lists', COUNT(*) FROM hotspot_lists
        UNION ALL SELECT 'hidden_hotspots', COUNT(*) FROM hidden_hotspots
        UNION ALL SELECT 'integration_tokens', COUNT(*) FROM integration_tokens
        UNION ALL SELECT 'magic_links', COUNT(*) FROM magic_links
        UNION ALL SELECT 'otp_codes', COUNT(*) FROM otp_codes
        UNION ALL SELECT 'rate_limits', COUNT(*) FROM rate_limits
        UNION ALL SELECT 'logs', COUNT(*) FROM logs
        UNION ALL SELECT 'system_samples', COUNT(*) FROM system_samples"#
    )
    .fetch_all(&state.db)
    .await?;

    let mut active_limits: Vec<AdminRateLimit> = sqlx::query!(
        r#"SELECT action, scope_type, scope_value, window_ms AS "window_ms!", count, expires_at
        FROM rate_limits WHERE expires_at > ? ORDER BY count DESC LIMIT 500"#,
        to
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|row| AdminRateLimit {
        limit: rate_limits::limit_for(&row.action, &row.scope_type, row.window_ms),
        action: row.action,
        scope_type: row.scope_type,
        scope_value: row.scope_value,
        count: row.count,
        window_ms: row.window_ms,
        expires_at: row.expires_at,
    })
    .collect();
    active_limits.sort_by_key(|row| {
        let throttled = row.limit.is_some_and(|limit| row.count > limit);
        (!throttled, -row.count)
    });
    active_limits.truncate(RATE_LIMIT_ROWS);

    let (size_bytes, wal_bytes) = metrics::database_file_sizes(&state.config.database_path);

    Ok(Json(AdminSystem {
        started_at: metrics::started_at().to_string(),
        cpu_count: metrics::cpu_count(),
        from,
        to,
        bucket_seconds,
        retention_days: metrics::RETENTION_DAYS,
        latest,
        samples,
        database: AdminSystemDatabase {
            size_bytes: size_bytes as i64,
            wal_bytes: wal_bytes as i64,
            tables,
        },
        rate_limits: active_limits,
    }))
}

async fn user_magic_link(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(user_id): Path<String>,
    ClientIp(ip): ClientIp,
) -> AppResult<Json<GenerateMagicLinkResponse>> {
    let requester = require_admin(&state, &session.user_id).await?;

    let user = sqlx::query!("SELECT id, email FROM users WHERE id = ?", user_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("User not found"))?;

    Ok(Json(
        build_magic_link(&state, &ip, &user.id, &user.email, &requester, None).await?,
    ))
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GenerateMagicLinkInput {
    #[ts(optional)]
    pub email: Option<String>,
}

async fn email_magic_link(
    State(state): State<SharedState>,
    Auth(session): Auth,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> AppResult<Json<GenerateMagicLinkResponse>> {
    let requester = require_admin(&state, &session.user_id).await?;
    let input: GenerateMagicLinkInput = parse_json(&body)?;
    let email = normalize_email(input.email.as_deref());

    if email.is_empty() || !is_valid_email(&email) {
        return Err(AppError::bad_request("A valid email is required"));
    }

    let found = find_or_create_user_by_email(&state.db, &email).await?;

    Ok(Json(
        build_magic_link(
            &state,
            &ip,
            &found.user.id,
            &found.user.email,
            &requester,
            Some(found.is_new_user),
        )
        .await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_ago_overflows_like_js_set_month() {
        let at = Local.with_ymd_and_hms(2026, 8, 31, 12, 0, 0).unwrap();
        let expected = Local.with_ymd_and_hms(2026, 3, 3, 12, 0, 0).unwrap();
        assert_eq!(months_ago(at, 6), expected.with_timezone(&Utc));
        let at = Local.with_ymd_and_hms(2026, 3, 15, 8, 30, 0).unwrap();
        let expected = Local.with_ymd_and_hms(2025, 9, 15, 8, 30, 0).unwrap();
        assert_eq!(months_ago(at, 6), expected.with_timezone(&Utc));
    }
}
