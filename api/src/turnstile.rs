use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::error::{AppError, AppResult};
use crate::state::AppState;

const VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

#[derive(Deserialize)]
struct VerifyResponse {
    #[serde(default)]
    success: bool,
}

pub async fn verify_turnstile(state: &AppState, token: Option<&str>, ip: &str) -> AppResult<()> {
    if state.config.is_dev {
        return Ok(());
    }
    let failed = || {
        AppError::new(
            StatusCode::FORBIDDEN,
            "Verification failed. Please refresh the page and try again.",
        )
    };
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        return Err(failed());
    };

    let mut body = Map::new();
    if let Some(secret) = &state.config.turnstile_secret_key {
        body.insert("secret".into(), Value::String(secret.clone()));
    }
    body.insert("response".into(), Value::String(token.into()));
    if ip != "unknown" {
        body.insert("remoteip".into(), Value::String(ip.into()));
    }

    let data: VerifyResponse = state
        .http
        .post(VERIFY_URL)
        .json(&body)
        .send()
        .await?
        .json()
        .await?;
    if !data.success {
        return Err(failed());
    }
    Ok(())
}
