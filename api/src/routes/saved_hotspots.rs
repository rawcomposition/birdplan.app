use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use sqlx::SqliteConnection;
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::db::json_list;
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::ids::nano_id;
use crate::js::{parse_body, primitive_to_string, truthy};
use crate::models::saved_hotspot::{SavedHotspot, SavedHotspotRow};
use crate::state::SharedState;
use crate::time;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(list).post(save))
        .route("/sync", patch(sync).delete(remove_sync))
        .route("/{hotspot_id}", delete(remove))
        .route("/{hotspot_id}/notes", patch(set_notes))
        .route("/{hotspot_id}/lists", patch(set_lists))
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedHotspotInput {
    #[serde(default)]
    #[ts(type = "string")]
    pub hotspot_id: Option<Value>,
    #[serde(default)]
    #[ts(type = "string")]
    pub name: Option<Value>,
    #[serde(default)]
    #[ts(type = "number")]
    pub lat: Option<Value>,
    #[serde(default)]
    #[ts(type = "number")]
    pub lng: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub species: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub list_ids: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HotspotSyncInput {
    #[serde(default)]
    #[ts(as = "Vec<HotspotSyncUpdate>")]
    pub updates: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HotspotSyncUpdate {
    #[serde(default)]
    #[ts(type = "string")]
    pub id: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub species: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub checklists: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub lat: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub lng: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    #[serde(default)]
    #[ts(type = "boolean")]
    pub deleted: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedHotspotNotesInput {
    #[serde(default)]
    #[ts(type = "string")]
    pub notes: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub lat: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub lng: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub species: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedHotspotListsInput {
    #[serde(default)]
    #[ts(type = "string[]")]
    pub list_ids: Option<Value>,
}

fn trimmed(value: Option<&Value>) -> &str {
    value
        .and_then(Value::as_str)
        .map(crate::js::trim)
        .unwrap_or("")
}

fn finite(value: Option<&Value>) -> Option<f64> {
    value.filter(|v| v.is_number()).and_then(Value::as_f64)
}

fn species(value: Option<&Value>) -> Option<i64> {
    finite(value).map(|species| species as i64)
}

fn coordinates(lat: Option<&Value>, lng: Option<&Value>) -> AppResult<(f64, f64)> {
    match (finite(lat), finite(lng)) {
        (Some(lat), Some(lng)) => Ok((lat, lng)),
        _ => Err(AppError::bad_request("Coordinates are required")),
    }
}

fn hotspot_id_param(raw: &str) -> AppResult<&str> {
    if raw.is_empty() {
        return Err(AppError::bad_request("Hotspot ID is required"));
    }
    Ok(raw)
}

async fn default_list_id(conn: &mut SqliteConnection, user_id: &str) -> AppResult<String> {
    sqlx::query_scalar!(
        "SELECT id FROM hotspot_lists WHERE user_id = ? ORDER BY created_at, rowid LIMIT 1",
        user_id
    )
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "Default list not found"))
}

async fn mark_lists_used(
    conn: &mut SqliteConnection,
    user_id: &str,
    list_ids: &[String],
) -> AppResult<()> {
    if list_ids.is_empty() {
        return Ok(());
    }
    let now = time::now();
    let ids = json_list(list_ids);
    sqlx::query!(
        "UPDATE hotspot_lists SET last_used_at = ?
        WHERE user_id = ? AND id IN (SELECT value FROM json_each(?))",
        now,
        user_id,
        ids
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn owned_list_ids(
    conn: &mut SqliteConnection,
    user_id: &str,
    list_ids: Option<&Value>,
) -> AppResult<Option<Vec<String>>> {
    let Some(list_ids) = list_ids.and_then(Value::as_array) else {
        return Ok(None);
    };
    let mut seen = HashSet::new();
    let ids: Vec<String> = list_ids
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| !id.is_empty() && seen.insert(*id))
        .map(str::to_string)
        .collect();
    if ids.is_empty() {
        return Ok(Some(ids));
    }
    let requested = json_list(&ids);
    let owned: HashSet<String> = sqlx::query_scalar!(
        "SELECT id FROM hotspot_lists WHERE user_id = ? AND id IN (SELECT value FROM json_each(?))",
        user_id,
        requested
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .collect();
    Ok(Some(
        ids.into_iter().filter(|id| owned.contains(id)).collect(),
    ))
}

async fn unhide(conn: &mut SqliteConnection, user_id: &str, hotspot_id: &str) -> AppResult<()> {
    sqlx::query!(
        "DELETE FROM hidden_hotspots WHERE user_id = ? AND hotspot_id = ?",
        user_id,
        hotspot_id
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn list(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<Vec<SavedHotspot>>> {
    let rows = sqlx::query_as!(
        SavedHotspotRow,
        r#"SELECT id, user_id, hotspot_id, name, lat, lng, species, notes,
            list_ids AS "list_ids: SqlJson<Vec<String>>", deleted_at, created_at, updated_at
        FROM saved_hotspots WHERE user_id = ? ORDER BY created_at DESC, rowid"#,
        session.user_id
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(SavedHotspot::from).collect()))
}

async fn save(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<SavedHotspot>> {
    let data: SavedHotspotInput = parse_body(body)?;
    let hotspot_id = trimmed(data.hotspot_id.as_ref());
    let name = trimmed(data.name.as_ref());
    if hotspot_id.is_empty() {
        return Err(AppError::bad_request("Hotspot ID is required"));
    }
    if name.is_empty() {
        return Err(AppError::bad_request("Name is required"));
    }
    let (lat, lng) = coordinates(data.lat.as_ref(), data.lng.as_ref())?;
    let species = species(data.species.as_ref());
    let user_id = session.user_id.as_str();

    let mut tx = crate::db::immediate(&state.db).await?;
    let requested = owned_list_ids(&mut tx, user_id, data.list_ids.as_ref()).await?;
    let list_ids = match &requested {
        Some(ids) if !ids.is_empty() => ids.clone(),
        _ => vec![default_list_id(&mut tx, user_id).await?],
    };
    let set_list_ids = requested.is_some();
    let id = nano_id();
    let now = time::now();
    let list_ids_json = SqlJson(&list_ids);
    let row = sqlx::query_as!(
        SavedHotspotRow,
        r#"INSERT INTO saved_hotspots
            (id, user_id, hotspot_id, name, lat, lng, species, list_ids, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
        ON CONFLICT (user_id, hotspot_id) DO UPDATE SET
            name = excluded.name,
            lat = excluded.lat,
            lng = excluded.lng,
            species = COALESCE(excluded.species, saved_hotspots.species),
            list_ids = CASE WHEN ?10 THEN excluded.list_ids ELSE saved_hotspots.list_ids END,
            updated_at = excluded.updated_at
        RETURNING id AS "id!", user_id AS "user_id!", hotspot_id AS "hotspot_id!", name AS "name!",
            lat AS "lat!", lng AS "lng!", species, notes,
            list_ids AS "list_ids!: SqlJson<Vec<String>>", deleted_at,
            created_at AS "created_at!", updated_at AS "updated_at!""#,
        id,
        user_id,
        hotspot_id,
        name,
        lat,
        lng,
        species,
        list_ids_json,
        now,
        set_list_ids
    )
    .fetch_one(&mut *tx)
    .await?;
    unhide(&mut tx, user_id, hotspot_id).await?;
    mark_lists_used(&mut tx, user_id, &list_ids).await?;
    tx.commit().await?;

    Ok(Json(row.into()))
}

fn cast_filter_id(value: Option<&Value>) -> AppResult<Option<String>> {
    match value {
        Some(Value::Object(_) | Value::Array(_)) => {
            Err(AppError::internal("Cast to string failed for hotspotId"))
        }
        value => Ok(primitive_to_string(value)),
    }
}

struct SyncOp {
    hotspot_id: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
    species: Option<i64>,
    name: Option<String>,
    deleted: bool,
}

async fn sync(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: HotspotSyncInput = parse_body(body)?;
    let Some(updates) = data
        .updates
        .as_ref()
        .and_then(Value::as_array)
        .filter(|updates| !updates.is_empty())
    else {
        return Ok(empty());
    };

    let mut ops = Vec::with_capacity(updates.len());
    for update in updates {
        let update: HotspotSyncUpdate = parse_body(update.clone())?;
        ops.push(SyncOp {
            lat: finite(update.lat.as_ref()),
            lng: finite(update.lng.as_ref()),
            species: species(update.species.as_ref()),
            name: update
                .name
                .as_ref()
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
                .map(str::to_string),
            deleted: truthy(update.deleted.as_ref()),
            hotspot_id: cast_filter_id(update.id.as_ref())?,
        });
    }

    let now = time::now();
    let mut tx = crate::db::immediate(&state.db).await?;
    for op in &ops {
        let Some(hotspot_id) = &op.hotspot_id else {
            continue;
        };
        sqlx::query!(
            "UPDATE saved_hotspots SET
                lat = COALESCE(?1, lat),
                lng = COALESCE(?2, lng),
                species = COALESCE(?3, species),
                name = COALESCE(?4, name),
                deleted_at = CASE WHEN ?5 THEN ?6 ELSE NULL END,
                updated_at = ?6
            WHERE user_id = ?7 AND hotspot_id = ?8 AND (NOT ?5 OR deleted_at IS NULL)",
            op.lat,
            op.lng,
            op.species,
            op.name,
            op.deleted,
            now,
            session.user_id,
            hotspot_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(empty())
}

async fn remove(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(raw_hotspot_id): Path<String>,
) -> AppResult<Json<Value>> {
    delete_saved_hotspot(&state, &session.user_id, &raw_hotspot_id).await
}

async fn remove_sync(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<Value>> {
    delete_saved_hotspot(&state, &session.user_id, "sync").await
}

async fn delete_saved_hotspot(
    state: &SharedState,
    user_id: &str,
    raw_hotspot_id: &str,
) -> AppResult<Json<Value>> {
    let hotspot_id = hotspot_id_param(raw_hotspot_id)?;
    sqlx::query!(
        "DELETE FROM saved_hotspots WHERE user_id = ? AND hotspot_id = ?",
        user_id,
        hotspot_id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}

async fn set_notes(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(raw_hotspot_id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let hotspot_id = hotspot_id_param(&raw_hotspot_id)?;
    let data: SavedHotspotNotesInput = parse_body(body)?;
    let notes = data
        .notes
        .as_ref()
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let user_id = session.user_id.as_str();
    let now = time::now();

    let mut tx = crate::db::immediate(&state.db).await?;
    let updated = sqlx::query!(
        "UPDATE saved_hotspots SET notes = ?, updated_at = ? WHERE user_id = ? AND hotspot_id = ?",
        notes,
        now,
        user_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() > 0 {
        if notes.is_empty() {
            sqlx::query!(
                "DELETE FROM saved_hotspots
                WHERE user_id = ? AND hotspot_id = ? AND json_array_length(list_ids) = 0",
                user_id,
                hotspot_id
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        return Ok(empty());
    }
    if notes.is_empty() {
        return Ok(empty());
    }

    let name = trimmed(data.name.as_ref());
    if name.is_empty() {
        return Err(AppError::bad_request("Name is required"));
    }
    let (lat, lng) = coordinates(data.lat.as_ref(), data.lng.as_ref())?;
    let species = species(data.species.as_ref());
    let id = nano_id();
    sqlx::query!(
        "INSERT INTO saved_hotspots
            (id, user_id, hotspot_id, name, lat, lng, species, notes, list_ids, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '[]', ?9, ?9)",
        id,
        user_id,
        hotspot_id,
        name,
        lat,
        lng,
        species,
        notes,
        now
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(empty())
}

async fn set_lists(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(raw_hotspot_id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let hotspot_id = hotspot_id_param(&raw_hotspot_id)?;
    let data: SavedHotspotListsInput = parse_body(body)?;
    let user_id = session.user_id.as_str();

    let mut tx = crate::db::immediate(&state.db).await?;
    let list_ids = owned_list_ids(&mut tx, user_id, data.list_ids.as_ref())
        .await?
        .ok_or_else(|| AppError::bad_request("List IDs are required"))?;

    let previous = sqlx::query_scalar!(
        r#"SELECT list_ids AS "list_ids: SqlJson<Vec<String>>"
        FROM saved_hotspots WHERE user_id = ? AND hotspot_id = ?"#,
        user_id,
        hotspot_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Saved hotspot not found"))?;

    let now = time::now();
    let list_ids_json = SqlJson(&list_ids);
    sqlx::query!(
        "UPDATE saved_hotspots SET list_ids = ?, updated_at = ? WHERE user_id = ? AND hotspot_id = ?",
        list_ids_json,
        now,
        user_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;

    if list_ids.is_empty() {
        sqlx::query!(
            "DELETE FROM saved_hotspots
            WHERE user_id = ? AND hotspot_id = ? AND (notes IS NULL OR notes = '')",
            user_id,
            hotspot_id
        )
        .execute(&mut *tx)
        .await?;
    } else {
        let previous: HashSet<String> = previous.0.into_iter().collect();
        let added: Vec<String> = list_ids
            .into_iter()
            .filter(|id| !previous.contains(id))
            .collect();
        unhide(&mut tx, user_id, hotspot_id).await?;
        mark_lists_used(&mut tx, user_id, &added).await?;
    }
    tx.commit().await?;
    Ok(empty())
}
