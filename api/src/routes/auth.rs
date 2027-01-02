use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::auth::Auth;
use crate::avatar::seed_gravatar;
use crate::config::{SESSION_INACTIVITY_DAYS, rate_limits};
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, JsonBody, UserAgent, empty};
use crate::js::truthy;
use crate::log::{LogInput, log_event};
use crate::magic_link::redeem_magic_link;
use crate::models::user::{User, UserResponse};
use crate::notify::send_ntfy_notification;
use crate::otp::{issue_otp, verify_otp};
use crate::rate_limit::enforce_rate_limit;
use crate::session::{SessionMeta, create_session, invalidate_session};
use crate::state::SharedState;
use crate::time;
use crate::turnstile::verify_turnstile;
use crate::users::{find_or_create_user_by_email, is_valid_email, normalize_email};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/request-code", post(request_code))
        .route("/otp-not-received", post(otp_not_received))
        .route("/verify-code", post(verify_code))
        .route("/redeem-magic-link", post(redeem))
        .route("/me", get(me))
        .route("/logout", post(logout))
}

fn ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}

fn require_string(value: Option<Value>) -> AppResult<String> {
    match value {
        Some(Value::String(s)) => Ok(s),
        other => Err(AppError::internal(format!(
            "Expected a string, got {other:?}"
        ))),
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RequestCodeInput {
    #[ts(optional)]
    pub email: Option<String>,
    #[ts(optional, as = "Option<String>")]
    pub turnstile_token: Option<Value>,
}

async fn request_code(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    JsonBody(input): JsonBody<RequestCodeInput>,
) -> AppResult<Json<Value>> {
    let email = normalize_email(input.email.as_deref());

    if email.is_empty() || !is_valid_email(&email) {
        return Ok(ok());
    }

    let token = match &input.turnstile_token {
        Some(Value::String(s)) => Some(s.clone()),
        value if truthy(value.as_ref()) => value.as_ref().map(Value::to_string),
        _ => None,
    };
    verify_turnstile(&state, token.as_deref(), &ip).await?;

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
    if !email_ok || !ip_ok {
        return Err(AppError::too_many_requests());
    }

    issue_otp(&state, &email, Some(&ip)).await?;

    Ok(ok())
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OtpNotReceivedInput {
    #[ts(optional)]
    pub email: Option<String>,
}

async fn otp_not_received(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    JsonBody(input): JsonBody<OtpNotReceivedInput>,
) -> AppResult<Json<Value>> {
    let email = normalize_email(input.email.as_deref());

    if email.is_empty() || !is_valid_email(&email) {
        return Ok(ok());
    }

    let email_ok = enforce_rate_limit(
        &state.db,
        "otp_not_received",
        "email",
        &email,
        rate_limits::OTP_NOT_RECEIVED_EMAIL,
    )
    .await?;
    let ip_ok = enforce_rate_limit(
        &state.db,
        "otp_not_received",
        "ip",
        &ip,
        rate_limits::OTP_NOT_RECEIVED_IP,
    )
    .await?;
    if !email_ok || !ip_ok {
        return Ok(ok());
    }

    log_event(
        &state.db,
        LogInput {
            kind: "otp_not_received",
            email: Some(&email),
            ip: Some(&ip),
            ..Default::default()
        },
    )
    .await;
    send_ntfy_notification(
        &state,
        "📭 OTP not received",
        &format!("{email} reported not receiving their sign-in code."),
    )
    .await;

    Ok(ok())
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VerifyCodeInput {
    #[ts(optional)]
    pub email: Option<String>,
    #[ts(optional, as = "Option<String>")]
    pub code: Option<Value>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VerifyCodeResponse {
    pub token: String,
    pub is_new_user: bool,
}

async fn verify_code(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    UserAgent(user_agent): UserAgent,
    JsonBody(input): JsonBody<VerifyCodeInput>,
) -> AppResult<Json<VerifyCodeResponse>> {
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

    verify_otp(
        &state.db,
        &email,
        input.code.as_ref().unwrap_or(&Value::Null),
    )
    .await?;

    let found = find_or_create_user_by_email(&state.db, &email).await?;

    let session = create_session(
        &state.db,
        &found.user.id,
        SessionMeta {
            user_agent,
            ip: Some(ip),
        },
    )
    .await?;

    Ok(Json(VerifyCodeResponse {
        token: session.token,
        is_new_user: found.is_new_user,
    }))
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RedeemMagicLinkInput {
    #[ts(optional, as = "Option<String>")]
    pub token: Option<Value>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RedeemMagicLinkResponse {
    pub token: String,
}

async fn redeem(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    UserAgent(user_agent): UserAgent,
    JsonBody(input): JsonBody<RedeemMagicLinkInput>,
) -> AppResult<Json<RedeemMagicLinkResponse>> {
    if !truthy(input.token.as_ref()) {
        return Err(AppError::bad_request("Missing token"));
    }

    let ip_ok = enforce_rate_limit(
        &state.db,
        "redeem_magic_link",
        "ip",
        &ip,
        rate_limits::REDEEM_MAGIC_LINK_IP,
    )
    .await?;
    if !ip_ok {
        return Err(AppError::too_many_requests());
    }

    let token = require_string(input.token)?;
    let redeemed = redeem_magic_link(
        &state.db,
        &token,
        SessionMeta {
            user_agent,
            ip: Some(ip.clone()),
        },
    )
    .await?;

    log_event(
        &state.db,
        LogInput {
            kind: "magic_link_redeemed",
            user_id: Some(&redeemed.user_id),
            ip: Some(&ip),
            ..Default::default()
        },
    )
    .await;

    Ok(Json(RedeemMagicLinkResponse {
        token: redeemed.session_token,
    }))
}

async fn me(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<UserResponse>> {
    let Some(mut user) = User::find(&state.db, &session.user_id).await? else {
        invalidate_session(&state.db, &session.id).await?;
        return Err(AppError::unauthorized());
    };

    let at = Utc::now();
    let now = time::format(at);
    let expires_at = time::format(at + Duration::days(SESSION_INACTIVITY_DAYS));
    sqlx::query!(
        "UPDATE sessions SET last_active_at = ?1, expires_at = ?2, updated_at = ?1 WHERE id = ?3",
        now,
        expires_at,
        session.id
    )
    .execute(&state.db)
    .await?;
    sqlx::query!(
        "UPDATE users SET last_active_at = ?1, updated_at = ?1 WHERE id = ?2",
        now,
        session.user_id
    )
    .execute(&state.db)
    .await?;

    if let Err(err) = seed_gravatar(&state, &mut user).await {
        tracing::error!("Failed to copy Gravatar photo of user {}: {err}", user.id);
    }

    Ok(Json(user.into_response(&state.storage)))
}

async fn logout(State(state): State<SharedState>, Auth(session): Auth) -> AppResult<Json<Value>> {
    invalidate_session(&state.db, &session.id).await?;
    Ok(empty())
}
