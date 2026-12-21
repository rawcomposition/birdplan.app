use axum::extract::State;
use axum::routing::{delete, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use ts_rs::TS;

use crate::auth::Auth;
use crate::config::rate_limits;
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, JsonBody, empty};
use crate::js::truthy;
use crate::otp::{issue_otp, verify_otp};
use crate::rate_limit::enforce_rate_limit;
use crate::session::invalidate_other_sessions;
use crate::state::SharedState;
use crate::time;
use crate::users::{is_valid_email, normalize_email};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", delete(delete_account))
        .route("/request-email-change", post(request_email_change))
        .route("/update-email", post(update_email))
}

fn email_in_use() -> AppError {
    AppError::bad_request("That email is already in use")
}

async fn email_taken_by_other(state: &SharedState, email: &str, user_id: &str) -> AppResult<bool> {
    let existing = sqlx::query_scalar!("SELECT id FROM users WHERE email = ?", email)
        .fetch_optional(&state.db)
        .await?;
    Ok(existing.is_some_and(|id| id != user_id))
}

async fn delete_account(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<Value>> {
    let user_id = session.user_id;

    let mut tx = crate::db::immediate(&state.db).await?;
    let email = sqlx::query_scalar!("SELECT email FROM users WHERE id = ?", user_id)
        .fetch_optional(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM participants WHERE user_id = ?", user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM trips WHERE owner_id = ?", user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM users WHERE id = ?", user_id)
        .execute(&mut *tx)
        .await?;
    if let Some(email) = email.filter(|email| !email.is_empty()) {
        sqlx::query!("DELETE FROM otp_codes WHERE email = ?", email)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    Ok(empty())
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RequestEmailChangeInput {
    #[ts(optional)]
    pub email: Option<String>,
}

async fn request_email_change(
    State(state): State<SharedState>,
    Auth(session): Auth,
    ClientIp(ip): ClientIp,
    JsonBody(input): JsonBody<RequestEmailChangeInput>,
) -> AppResult<Json<Value>> {
    let email = normalize_email(input.email.as_deref());
    if email.is_empty() || !is_valid_email(&email) {
        return Err(AppError::bad_request("A valid email is required"));
    }

    let email_ok = enforce_rate_limit(
        &state.db,
        "request_code",
        "email",
        &email,
        rate_limits::REQUEST_CODE_EMAIL,
    )
    .await?;
    let ip_ok = enforce_rate_limit(
        &state.db,
        "request_code",
        "ip",
        &ip,
        rate_limits::REQUEST_CODE_IP,
    )
    .await?;
    let user_ok = enforce_rate_limit(
        &state.db,
        "request_code",
        "userId",
        &session.user_id,
        rate_limits::REQUEST_CODE_IP,
    )
    .await?;
    if !email_ok || !ip_ok || !user_ok {
        return Err(AppError::too_many_requests());
    }

    if email_taken_by_other(&state, &email, &session.user_id).await? {
        return Err(email_in_use());
    }

    issue_otp(&state, &email, Some(&ip)).await?;

    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateEmailInput {
    #[ts(optional)]
    pub email: Option<String>,
    #[ts(optional, as = "Option<String>")]
    pub code: Option<Value>,
}

async fn update_email(
    State(state): State<SharedState>,
    Auth(session): Auth,
    ClientIp(ip): ClientIp,
    JsonBody(input): JsonBody<UpdateEmailInput>,
) -> AppResult<Json<Value>> {
    let email = normalize_email(input.email.as_deref());
    if email.is_empty() || !truthy(input.code.as_ref()) {
        return Err(AppError::bad_request("Email and code are required"));
    }

    let email_ok = enforce_rate_limit(
        &state.db,
        "verify_code",
        "email",
        &email,
        rate_limits::VERIFY_CODE_EMAIL,
    )
    .await?;
    let ip_ok = enforce_rate_limit(
        &state.db,
        "verify_code",
        "ip",
        &ip,
        rate_limits::VERIFY_CODE_IP,
    )
    .await?;
    if !email_ok || !ip_ok {
        return Err(AppError::too_many_requests());
    }

    if email_taken_by_other(&state, &email, &session.user_id).await? {
        return Err(email_in_use());
    }

    verify_otp(
        &state.db,
        &email,
        input.code.as_ref().unwrap_or(&Value::Null),
    )
    .await?;

    let now = time::now();
    let updated = sqlx::query!(
        "UPDATE users SET email = ?, updated_at = ? WHERE id = ?",
        email,
        now,
        session.user_id
    )
    .execute(&state.db)
    .await;
    match updated {
        Err(err) if crate::db::is_unique_violation(&err) => return Err(email_in_use()),
        result => {
            result?;
        }
    }

    invalidate_other_sessions(&state.db, &session.user_id, &session.id).await?;

    Ok(Json(json!({ "message": "Email updated successfully" })))
}
