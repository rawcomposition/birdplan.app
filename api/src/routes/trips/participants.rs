use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::config::rate_limits;
use crate::email::send_invite_email;
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty, parse_json};
use crate::ids::nano_id;
use crate::js::{cast_string, truthy};
use crate::models::participant::{Participant, ParticipantListMode, ParticipantStatus};
use crate::models::trip::TripRow;
use crate::models::user::User;
use crate::participants::{is_editor_in_roster, is_trip_editor, participant_effective_list};
use crate::rate_limit::enforce_rate_limit;
use crate::routes::profile::{AddToLifelistInput, LifelistImportInput};
use crate::state::{AppState, SharedState};
use crate::taxonomy::sci_names_to_codes;
use crate::time;
use crate::users::normalize_email;
use crate::utils::{InviteToken, new_invite_token};

const ALREADY_ADDED_MESSAGE: &str = "That person has already been added to this trip";

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(list).post(add))
        .route("/{id}", patch(rename).delete(remove))
        .route("/{id}/resend", post(resend))
        .route("/{id}/mode", patch(set_mode))
        .route("/{id}/list", put(import_list).delete(clear_list))
        .route("/{id}/seen", post(mark_seen))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ParticipantView {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub photo_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub email: Option<String>,
    pub status: ParticipantStatus,
    pub list_mode: ParticipantListMode,
    pub is_owner: bool,
    pub is_me: bool,
    pub count: usize,
    pub has_list: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AddParticipantResponse {
    pub id: String,
}

#[derive(TS)]
#[ts(
    export,
    rename = "AddParticipantInput",
    type = "{ type: \"invite\", email: string, upgradeId?: string, sciNames?: Array<string> } | { type: \"named\", name: string, sciNames?: Array<string> }"
)]
#[allow(dead_code)]
pub struct AddParticipantInputExport;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddParticipantInput {
    #[serde(rename = "type")]
    pub kind: Option<Value>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub upgrade_id: Option<String>,
    pub sci_names: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct UpdateParticipantInput {
    #[ts(type = "string")]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateListModeInput {
    #[ts(type = "\"world\" | \"custom\"")]
    pub list_mode: Option<Value>,
}

fn participant_not_found() -> AppError {
    AppError::not_found("Participant not found")
}

async fn inviter_name(state: &AppState, user_id: &str) -> AppResult<String> {
    let name = sqlx::query_scalar!("SELECT name FROM users WHERE id = ?", user_id)
        .fetch_optional(&state.db)
        .await?
        .flatten();
    Ok(name.unwrap_or_default())
}

async fn ensure_invite_allowed(state: &AppState, user_id: &str) -> AppResult<()> {
    let allowed = enforce_rate_limit(
        &state.db,
        "invite",
        "user",
        user_id,
        rate_limits::INVITE_USER,
    )
    .await?;
    if allowed {
        Ok(())
    } else {
        Err(AppError::too_many_requests())
    }
}

async fn send_invite(
    state: &AppState,
    trip_name: &str,
    from_name: &str,
    email: &str,
    invite: &InviteToken,
) -> AppResult<()> {
    let url = format!(
        "{}/accept/{}",
        state.config.frontend_url, invite.invite_token
    );
    send_invite_email(state, trip_name, from_name, email, &url).await
}

async fn find_participant_and_trip(
    state: &AppState,
    trip_id: &str,
    id: &str,
) -> AppResult<(Participant, TripRow)> {
    let participant = Participant::find(&state.db, id, trip_id).await?;
    let trip = TripRow::find(&state.db, trip_id).await?;
    match (participant, trip) {
        (Some(participant), Some(trip)) => Ok((participant, trip)),
        _ => Err(participant_not_found()),
    }
}

async fn can_manage_list(
    state: &AppState,
    p: &Participant,
    trip: &TripRow,
    user_id: &str,
) -> AppResult<bool> {
    let is_self = p.user_id.as_deref() == Some(user_id);
    let is_name_only = p.user_id.is_none() && p.status == ParticipantStatus::Active;
    let is_pending_invite = p.user_id.is_none() && p.status == ParticipantStatus::Pending;
    Ok(is_self
        || (is_name_only && is_trip_editor(&state.db, &trip.id, Some(user_id)).await?)
        || (is_pending_invite && trip.owner_id == user_id))
}

async fn list(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
) -> AppResult<Json<Vec<ParticipantView>>> {
    let trip = TripRow::find(&state.db, &trip_id)
        .await?
        .ok_or_else(|| AppError::not_found("Trip not found"))?;

    let roster = Participant::list_for_trip(&state.db, &trip_id).await?;
    let user_id = session.user_id.as_str();
    let is_editor = is_editor_in_roster(&roster, Some(user_id));
    if !trip.is_public && !is_editor {
        return Err(AppError::forbidden());
    }

    let user_ids: Vec<String> = roster.iter().filter_map(|p| p.user_id.clone()).collect();
    let users_by_id = User::find_many(&state.db, &user_ids).await?;

    let views = roster
        .iter()
        .map(|p| {
            let user = p.user_id.as_ref().and_then(|id| users_by_id.get(id));
            let email = match &p.user_id {
                Some(_) => user.map(|u| u.email.clone()),
                None => p.email.clone(),
            };
            ParticipantView {
                id: p.id.clone(),
                user_id: p.user_id.clone(),
                name: p.name.clone(),
                photo_url: user.and_then(|u| state.storage.image_url(u.photo_file.as_deref())),
                email: email.filter(|_| is_editor),
                status: p.status,
                list_mode: p.list_mode,
                is_owner: p.is_owner,
                is_me: p.user_id.as_deref() == Some(user_id),
                count: participant_effective_list(p, &users_by_id).len(),
                has_list: (p.status == ParticipantStatus::Active
                    && p.list_mode == ParticipantListMode::World)
                    || p.lifelist_updated_at.is_some(),
            }
        })
        .collect();

    Ok(Json(views))
}

async fn add(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    body: Bytes,
) -> AppResult<Json<AddParticipantResponse>> {
    let trip = TripRow::find(&state.db, &trip_id).await?;
    let is_editor = is_trip_editor(&state.db, &trip_id, Some(&session.user_id)).await?;
    let trip = trip.ok_or_else(|| AppError::not_found("Trip not found"))?;
    if !is_editor {
        return Err(AppError::forbidden());
    }

    let inviter_name = inviter_name(&state, &session.user_id).await?;
    let body: AddParticipantInput = parse_json(&body)?;
    let sci_names = body.sci_names.unwrap_or_default();

    if body.kind.as_ref().and_then(Value::as_str) == Some("named") {
        let name = body.name.as_deref().map(str::trim).unwrap_or_default();
        if name.is_empty() {
            return Err(AppError::bad_request("Name is required"));
        }
        let codes = lookup_codes(&state, &sci_names).await?;
        let id = nano_id();
        let now = time::now();
        let lifelist_updated_at = (!codes.is_empty()).then(|| now.clone());
        let lifelist = SqlJson(&codes);
        sqlx::query!(
            "INSERT INTO participants
                (id, trip_id, status, name, list_mode, lifelist, lifelist_updated_at, is_owner,
                created_at, updated_at)
            VALUES (?, ?, 'active', ?, 'custom', ?, ?, 0, ?, ?)",
            id,
            trip_id,
            name,
            lifelist,
            lifelist_updated_at,
            now,
            now
        )
        .execute(&state.db)
        .await?;
        return Ok(Json(AddParticipantResponse { id }));
    }

    let email = normalize_email(body.email.as_deref());
    if email.is_empty() {
        return Err(AppError::bad_request("Email is required"));
    }

    let invited_user_id = sqlx::query_scalar!("SELECT id FROM users WHERE email = ?", email)
        .fetch_optional(&state.db)
        .await?;
    let duplicate = sqlx::query_scalar!(
        r#"SELECT 1 AS "found!: i64" FROM participants
        WHERE trip_id = ?1 AND (email = ?2 OR (?3 IS NOT NULL AND user_id = ?3)) LIMIT 1"#,
        trip_id,
        email,
        invited_user_id
    )
    .fetch_optional(&state.db)
    .await?;
    if duplicate.is_some() {
        return Err(AppError::bad_request(ALREADY_ADDED_MESSAGE));
    }
    ensure_invite_allowed(&state, &session.user_id).await?;

    let invite = new_invite_token();

    if let Some(upgrade_id) = body.upgrade_id.filter(|id| !id.is_empty()) {
        let named = Participant::find(&state.db, &upgrade_id, &trip_id).await?;
        let Some(named) = named.filter(|p| p.user_id.is_none()) else {
            return Err(AppError::bad_request("Cannot upgrade this participant"));
        };
        let list_mode = if named.lifelist.is_empty() {
            "world"
        } else {
            "custom"
        };
        let now = time::now();
        let result = sqlx::query!(
            "UPDATE participants
            SET email = ?, status = 'pending', list_mode = ?, invite_token = ?,
                invite_expires_at = ?, updated_at = ?
            WHERE id = ? AND user_id IS NULL",
            email,
            list_mode,
            invite.invite_token,
            invite.invite_expires_at,
            now,
            upgrade_id
        )
        .execute(&state.db)
        .await;
        match result {
            Err(err) if crate::db::is_unique_violation(&err) => {
                return Err(AppError::bad_request(ALREADY_ADDED_MESSAGE));
            }
            result => {
                if result?.rows_affected() == 0 {
                    return Err(AppError::bad_request("Cannot upgrade this participant"));
                }
            }
        };
        send_invite(&state, &trip.name, &inviter_name, &email, &invite).await?;
        return Ok(Json(AddParticipantResponse { id: upgrade_id }));
    }

    let codes = lookup_codes(&state, &sci_names).await?;
    let id = nano_id();
    let now = time::now();
    let list_mode = if codes.is_empty() { "world" } else { "custom" };
    let lifelist_updated_at = (!codes.is_empty()).then(|| now.clone());
    let lifelist = SqlJson(&codes);
    let result = sqlx::query!(
        "INSERT INTO participants
            (id, trip_id, status, email, list_mode, lifelist, lifelist_updated_at, is_owner,
            invite_token, invite_expires_at, created_at, updated_at)
        VALUES (?, ?, 'pending', ?, ?, ?, ?, 0, ?, ?, ?, ?)",
        id,
        trip_id,
        email,
        list_mode,
        lifelist,
        lifelist_updated_at,
        invite.invite_token,
        invite.invite_expires_at,
        now,
        now
    )
    .execute(&state.db)
    .await;
    match result {
        Err(err) if crate::db::is_unique_violation(&err) => {
            return Err(AppError::bad_request(ALREADY_ADDED_MESSAGE));
        }
        result => result?,
    };

    send_invite(&state, &trip.name, &inviter_name, &email, &invite).await?;
    Ok(Json(AddParticipantResponse { id }))
}

async fn lookup_codes(state: &AppState, sci_names: &[String]) -> AppResult<Vec<String>> {
    if sci_names.is_empty() {
        return Ok(Vec::new());
    }
    sci_names_to_codes(state, sci_names).await
}

async fn rename(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    if !is_trip_editor(&state.db, &trip_id, Some(&session.user_id)).await? {
        return Err(AppError::forbidden());
    }

    let p = Participant::find(&state.db, &id, &trip_id)
        .await?
        .ok_or_else(participant_not_found)?;
    if p.user_id.is_some() {
        return Err(AppError::bad_request("Can't rename a registered user"));
    }

    let body: UpdateParticipantInput = parse_json(&body)?;
    let name = body.name.as_deref().map(str::trim).unwrap_or_default();
    if name.is_empty() {
        return Err(AppError::bad_request("Name is required"));
    }

    let now = time::now();
    sqlx::query!(
        "UPDATE participants SET name = ?, updated_at = ? WHERE id = ?",
        name,
        now,
        id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}

async fn resend(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    let (p, trip) = find_participant_and_trip(&state, &trip_id, &id).await?;
    if !is_trip_editor(&state.db, &trip_id, Some(&session.user_id)).await? {
        return Err(AppError::forbidden());
    }
    let email = match &p.email {
        Some(email) if p.status == ParticipantStatus::Pending && !email.is_empty() => email,
        _ => return Err(AppError::bad_request("No pending invite to resend")),
    };

    ensure_invite_allowed(&state, &session.user_id).await?;
    let inviter_name = inviter_name(&state, &session.user_id).await?;

    let invite = new_invite_token();
    let now = time::now();
    sqlx::query!(
        "UPDATE participants SET invite_token = ?, invite_expires_at = ?, updated_at = ?
        WHERE id = ?",
        invite.invite_token,
        invite.invite_expires_at,
        now,
        id
    )
    .execute(&state.db)
    .await?;

    send_invite(&state, &trip.name, &inviter_name, email, &invite).await?;
    Ok(empty())
}

async fn set_mode(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let p = Participant::find(&state.db, &id, &trip_id)
        .await?
        .ok_or_else(participant_not_found)?;
    if p.user_id.as_deref() != Some(session.user_id.as_str()) {
        return Err(AppError::forbidden());
    }

    let body: UpdateListModeInput = parse_json(&body)?;
    let now = time::now();
    match body.list_mode.as_ref().and_then(Value::as_str) {
        Some("world") => {
            sqlx::query!(
                "UPDATE participants
                SET list_mode = 'world', lifelist = '[]', lifelist_updated_at = NULL, updated_at = ?
                WHERE id = ?",
                now,
                id
            )
            .execute(&state.db)
            .await?;
        }
        Some("custom") => {
            sqlx::query!(
                "UPDATE participants SET list_mode = 'custom', updated_at = ? WHERE id = ?",
                now,
                id
            )
            .execute(&state.db)
            .await?;
        }
        _ => return Err(AppError::bad_request("Invalid list mode")),
    }
    Ok(empty())
}

async fn import_list(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let (p, trip) = find_participant_and_trip(&state, &trip_id, &id).await?;
    if !can_manage_list(&state, &p, &trip, &session.user_id).await? {
        return Err(AppError::forbidden());
    }

    let body: LifelistImportInput = parse_json(&body)?;
    let Some(Value::Array(sci_names)) = body.sci_names else {
        return Err(AppError::bad_request("Missing sciNames"));
    };
    let sci_names: Vec<String> = sci_names
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();

    let codes = sci_names_to_codes(&state, &sci_names).await?;
    let lifelist = SqlJson(&codes);
    let now = time::now();
    sqlx::query!(
        "UPDATE participants
        SET lifelist = ?, lifelist_updated_at = ?, list_mode = 'custom', updated_at = ?
        WHERE id = ?",
        lifelist,
        now,
        now,
        id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}

async fn clear_list(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    let (p, trip) = find_participant_and_trip(&state, &trip_id, &id).await?;
    if !can_manage_list(&state, &p, &trip, &session.user_id).await? {
        return Err(AppError::forbidden());
    }

    let now = time::now();
    let reset_mode = p.user_id.is_some();
    sqlx::query!(
        "UPDATE participants
        SET lifelist = '[]', lifelist_updated_at = NULL,
            list_mode = CASE WHEN ? THEN 'world' ELSE list_mode END, updated_at = ?
        WHERE id = ?",
        reset_mode,
        now,
        id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}

async fn mark_seen(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
    JsonBody(body): JsonBody<AddToLifelistInput>,
) -> AppResult<Json<Value>> {
    let code = body
        .code
        .filter(|code| truthy(Some(code)))
        .ok_or_else(|| AppError::bad_request("Missing code"))?;

    let (p, trip) = find_participant_and_trip(&state, &trip_id, &id).await?;

    let is_self = p.user_id.as_deref() == Some(session.user_id.as_str());
    let is_owner_managing_named = p.user_id.is_none() && trip.owner_id == session.user_id;
    if !is_self && !is_owner_managing_named {
        return Err(AppError::forbidden());
    }

    let code = cast_string(Some(&code))?;
    let now = time::now();
    match (&p.user_id, p.list_mode) {
        (Some(user_id), ParticipantListMode::World) => {
            sqlx::query!(
                "UPDATE users
                SET lifelist = CASE WHEN EXISTS (SELECT 1 FROM json_each(lifelist) WHERE value = ?1)
                        THEN lifelist ELSE json_insert(lifelist, '$[#]', ?1) END,
                    exceptions = (SELECT json_group_array(value ORDER BY key)
                        FROM json_each(exceptions) WHERE value != ?1),
                    updated_at = ?2
                WHERE id = ?3",
                code,
                now,
                user_id
            )
            .execute(&state.db)
            .await?;
        }
        _ => {
            sqlx::query!(
                "UPDATE participants
                SET lifelist = CASE WHEN EXISTS (SELECT 1 FROM json_each(lifelist) WHERE value = ?1)
                        THEN lifelist ELSE json_insert(lifelist, '$[#]', ?1) END,
                    lifelist_updated_at = ?2, updated_at = ?2
                WHERE id = ?3",
                code,
                now,
                id
            )
            .execute(&state.db)
            .await?;
        }
    }
    Ok(empty())
}

async fn remove(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, id)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    let p = Participant::find(&state.db, &id, &trip_id)
        .await?
        .ok_or_else(participant_not_found)?;
    if p.is_owner {
        return Err(AppError::bad_request("Cannot remove the trip owner"));
    }

    let is_self = p.user_id.as_deref() == Some(session.user_id.as_str());
    let is_editor = is_trip_editor(&state.db, &trip_id, Some(&session.user_id)).await?;
    if !is_self && !is_editor {
        return Err(AppError::forbidden());
    }

    sqlx::query!("DELETE FROM participants WHERE id = ?", id)
        .execute(&state.db)
        .await?;
    Ok(empty())
}
