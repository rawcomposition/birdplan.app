use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use ts_rs::TS;

use crate::auth::MaybeAuth;
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, UserAgent};
use crate::ids::nano_id;
use crate::models::participant::{Participant, ParticipantStatus};
use crate::models::user::User;
use crate::session::{SessionMeta, create_session};
use crate::state::SharedState;
use crate::time;
use crate::users::normalize_email;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/{token}/invite", get(invite_info))
        .route("/{token}/accept", post(accept_invite))
}

const INVITE_INVALID: &str = "This invite link is no longer valid. It may have already been used.";

fn invite_expired() -> AppError {
    AppError::new(
        StatusCode::GONE,
        "This invite has expired. Ask the trip owner to send you a new one.",
    )
}

fn is_expired(invite: &Participant) -> bool {
    invite
        .invite_expires_at
        .as_deref()
        .and_then(time::to_ms)
        .is_some_and(|ms| ms < time::now_ms())
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InviteInfo {
    pub trip_id: String,
    pub trip_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub inviter_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub email: Option<String>,
    pub status: ParticipantStatus,
    pub account_exists: bool,
}

pub(super) async fn invite_info(
    State(state): State<SharedState>,
    Path(token): Path<String>,
) -> AppResult<Json<InviteInfo>> {
    let invite = Participant::find_by_invite_token(&state.db, &token)
        .await?
        .ok_or_else(|| AppError::not_found(INVITE_INVALID))?;
    if is_expired(&invite) {
        return Err(invite_expired());
    }

    let trip = sqlx::query!(
        "SELECT trips.name, users.name AS inviter_name
        FROM trips LEFT JOIN users ON users.id = trips.owner_id
        WHERE trips.id = ?",
        invite.trip_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("This invite no longer exists."))?;

    let email = normalize_email(invite.email.as_deref());
    let account_exists = !email.is_empty()
        && sqlx::query_scalar!("SELECT id FROM users WHERE email = ?", email)
            .fetch_optional(&state.db)
            .await?
            .is_some();

    Ok(Json(InviteInfo {
        trip_id: invite.trip_id,
        trip_name: trip.name,
        inviter_name: trip.inviter_name,
        email: invite.email,
        status: invite.status,
        account_exists,
    }))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AcceptInviteResponse {
    pub trip_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub token: Option<String>,
    pub has_name: bool,
    pub has_lifelist: bool,
}

async fn find_or_insert_invited_user(state: &SharedState, email: &str) -> AppResult<Option<User>> {
    let id = nano_id();
    let now = time::now();
    let inserted = sqlx::query!(
        "INSERT INTO users (id, email, last_active_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?3, ?3)",
        id,
        email,
        now
    )
    .execute(&state.db)
    .await;
    match inserted {
        Ok(_) => User::find(&state.db, &id).await,
        Err(err) if crate::db::is_unique_violation(&err) => {
            User::find_by_email(&state.db, email).await
        }
        Err(err) => Err(err.into()),
    }
}

async fn accept_invite(
    State(state): State<SharedState>,
    session: MaybeAuth,
    Path(token): Path<String>,
    ClientIp(ip): ClientIp,
    UserAgent(user_agent): UserAgent,
) -> AppResult<Json<AcceptInviteResponse>> {
    let session = session.0;
    let pending = Participant::find_by_invite_token(&state.db, &token)
        .await?
        .ok_or_else(|| AppError::new(StatusCode::GONE, INVITE_INVALID))?;

    if is_expired(&pending) {
        return Err(invite_expired());
    }

    let mut user = match &session {
        Some(session) => User::find(&state.db, &session.user_id).await?,
        None => User::find_by_email(&state.db, &normalize_email(pending.email.as_deref())).await?,
    };

    if session.is_some() {
        if user.is_none() {
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "Your session is no longer valid.",
            ));
        }
    } else {
        let invited_email = normalize_email(pending.email.as_deref());
        if invited_email.is_empty() {
            return Err(AppError::bad_request("This invite cannot be accepted."));
        }
        if user.is_none() {
            user = find_or_insert_invited_user(&state, &invited_email).await?;
        }
    }
    let Some(user) = user else {
        return Err(AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to accept this invite.",
        ));
    };

    let name = user
        .name
        .clone()
        .filter(|n| !n.is_empty())
        .or_else(|| pending.name.clone().filter(|n| !n.is_empty()));

    let existing = sqlx::query_scalar!(
        "SELECT id FROM participants WHERE trip_id = ? AND user_id = ? AND status = 'active'",
        pending.trip_id,
        user.id
    )
    .fetch_optional(&state.db)
    .await?;

    if let Some(existing_id) = existing {
        if existing_id != pending.id {
            sqlx::query!(
                "DELETE FROM participants WHERE id = ? AND status = 'pending'",
                pending.id
            )
            .execute(&state.db)
            .await?;
        }
    } else {
        let now = time::now();
        let result = sqlx::query!(
            "UPDATE participants SET
                status = 'active',
                user_id = ?1,
                name = COALESCE(?2, name),
                invite_token = NULL,
                invite_expires_at = NULL,
                email = NULL,
                updated_at = ?3
            WHERE id = ?4 AND status = 'pending' AND user_id IS NULL AND invite_token = ?5",
            user.id,
            name,
            now,
            pending.id,
            token
        )
        .execute(&state.db)
        .await;
        let matched = match result {
            Ok(done) => done.rows_affected() > 0,
            Err(err) if crate::db::is_unique_violation(&err) => {
                sqlx::query!(
                    "DELETE FROM participants WHERE id = ? AND status = 'pending'",
                    pending.id
                )
                .execute(&state.db)
                .await?;
                true
            }
            Err(err) => return Err(err.into()),
        };
        if !matched {
            let reread =
                sqlx::query_scalar!("SELECT user_id FROM participants WHERE id = ?", pending.id)
                    .fetch_optional(&state.db)
                    .await?
                    .flatten();
            if reread.as_deref() != Some(user.id.as_str()) {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "This invite has already been accepted.",
                ));
            }
        }
    }

    let session_token = match session {
        Some(_) => None,
        None => Some(
            create_session(
                &state.db,
                &user.id,
                SessionMeta {
                    user_agent,
                    ip: Some(ip),
                },
            )
            .await?
            .token,
        ),
    };

    Ok(Json(AcceptInviteResponse {
        trip_id: pending.trip_id,
        token: session_token,
        has_name: user.name.as_deref().is_some_and(|n| !n.is_empty()),
        has_lifelist: !user.lifelist.is_empty(),
    }))
}
