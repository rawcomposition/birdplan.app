use axum::extract::FromRequestParts;
use axum::http::{HeaderMap, header, request::Parts};

use crate::error::AppError;
use crate::session::{Session, validate_session_token};
use crate::state::SharedState;

pub struct Auth(pub Session);

pub struct MaybeAuth(pub Option<Session>);

fn bearer_token(headers: &HeaderMap) -> &str {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .unwrap_or("")
}

impl FromRequestParts<SharedState> for Auth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(&parts.headers);
        if token.is_empty() {
            return Err(AppError::unauthorized());
        }
        validate_session_token(&state.db, token)
            .await?
            .map(Auth)
            .ok_or_else(AppError::unauthorized)
    }
}

impl FromRequestParts<SharedState> for MaybeAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(&parts.headers);
        if token.is_empty() {
            return Ok(MaybeAuth(None));
        }
        Ok(MaybeAuth(validate_session_token(&state.db, token).await?))
    }
}

impl MaybeAuth {
    pub fn user_id(&self) -> Option<&str> {
        self.0.as_ref().map(|session| session.user_id.as_str())
    }

    pub fn require(self) -> Result<Session, AppError> {
        self.0.ok_or_else(AppError::unauthorized)
    }
}
