use axum::extract::{Path, State};
use axum::routing::{get, patch};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::js::parse_body;
use crate::models::hotspot_list::HotspotList;
use crate::state::SharedState;
use crate::time;
use crate::utils::parse_client_id;

const MAX_NAME_LENGTH: usize = 100;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", patch(rename).delete(remove))
}

#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct HotspotListInput {
    #[serde(default)]
    #[ts(type = "string")]
    pub name: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct HotspotListCreateInput {
    #[serde(default, rename = "_id")]
    #[ts(type = "string")]
    pub id: Option<Value>,
    #[serde(default)]
    #[ts(type = "string")]
    pub name: Option<Value>,
}

fn parse_name(name: Option<&Value>) -> AppResult<String> {
    let name = name
        .and_then(Value::as_str)
        .map(crate::js::trim)
        .unwrap_or("");
    if name.is_empty() {
        return Err(AppError::bad_request("Name is required"));
    }
    if name.encode_utf16().count() > MAX_NAME_LENGTH {
        return Err(AppError::bad_request("Name is too long"));
    }
    Ok(name.to_string())
}

async fn list(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<Vec<HotspotList>>> {
    let rows = sqlx::query_as!(
        HotspotList,
        "SELECT id, user_id, name, last_used_at, created_at FROM hotspot_lists
        WHERE user_id = ?
        ORDER BY last_used_at IS NULL, last_used_at DESC, created_at, rowid",
        session.user_id
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

async fn create(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<HotspotList>> {
    let data: HotspotListCreateInput = parse_body(body)?;
    let id = parse_client_id(data.id.as_ref())?;
    let name = parse_name(data.name.as_ref())?;
    let now = time::now();
    sqlx::query!(
        "INSERT INTO hotspot_lists (id, user_id, name, created_at) VALUES (?, ?, ?, ?)",
        id,
        session.user_id,
        name,
        now
    )
    .execute(&state.db)
    .await?;
    Ok(Json(HotspotList {
        id,
        user_id: session.user_id,
        name,
        last_used_at: None,
        created_at: now,
    }))
}

async fn rename(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: HotspotListInput = parse_body(body)?;
    let name = parse_name(data.name.as_ref())?;
    let result = sqlx::query!(
        "UPDATE hotspot_lists SET name = ? WHERE id = ? AND user_id = ?",
        name,
        id,
        session.user_id
    )
    .execute(&state.db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found("List not found"));
    }
    Ok(empty())
}

async fn remove(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    let now = time::now();
    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "DELETE FROM hotspot_lists WHERE id = ? AND user_id = ?",
        id,
        session.user_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found("List not found"));
    }
    sqlx::query!(
        "UPDATE saved_hotspots
        SET list_ids = (SELECT json_group_array(value ORDER BY key) FROM json_each(list_ids) WHERE value != ?1),
            updated_at = ?2
        WHERE user_id = ?3 AND EXISTS (SELECT 1 FROM json_each(list_ids) WHERE value = ?1)",
        id,
        now,
        session.user_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM saved_hotspots
        WHERE user_id = ? AND json_array_length(list_ids) = 0 AND (notes IS NULL OR notes = '')",
        session.user_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(empty())
}
