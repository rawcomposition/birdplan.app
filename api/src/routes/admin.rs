use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, parse_json};
use crate::log::{LogInput, log_event};
use crate::magic_link::issue_magic_link;
use crate::state::SharedState;
use crate::time;
use crate::users::{find_or_create_user_by_email, is_valid_email, normalize_email};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(dashboard))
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

    let users = sqlx::query_as!(
        AdminDashboardUser,
        "SELECT id, name, email, photo_url, created_at, last_active_at, last_authenticated_at
        FROM users ORDER BY created_at, rowid"
    )
    .fetch_all(&state.db)
    .await?;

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
