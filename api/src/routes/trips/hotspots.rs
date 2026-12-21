use axum::extract::{Path, State};
use axum::http::header;
use axum::routing::{delete, patch, post};
use axum::{Json, Router};
use serde::Serialize;
use serde_json::Value;
use sqlx::types::Json as SqlJson;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::auth::{Auth, MaybeAuth};
use crate::error::{AppError, AppResult};
use crate::hotspot_import::build_imported_hotspots;
use crate::http::{JsonBody, empty};
use crate::js::{
    as_object, cast_date, cast_integer, cast_number, cast_string, field, parse_body, truthy,
};
use crate::models::trip::{HotspotFav, find_hotspot, touch_trip};
use crate::participants::{ensure_trip_editor, load_editable_trip};
use crate::routes::saved_hotspots::HotspotSyncUpdate;
use crate::state::{AppState, SharedState};
use crate::time;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", post(add_hotspot))
        .route(
            "/import",
            post(import_hotspots).delete(delete_static_segment),
        )
        .route("/sync", patch(sync_hotspots).delete(delete_static_segment))
        .route("/{hotspot_id}", delete(delete_hotspot))
        .route("/{hotspot_id}/translate-name", patch(translate_name))
        .route("/{hotspot_id}/add-species-fav", post(add_species_fav))
        .route("/{hotspot_id}/notes", patch(set_notes))
        .route(
            "/{hotspot_id}/remove-species-fav",
            patch(remove_species_fav),
        )
        .route("/{hotspot_id}/reset-name", patch(reset_name))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranslateNameResponse {
    pub original_name: String,
    pub translated_name: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct TripImportResponse {
    pub added: usize,
}

#[derive(TS)]
#[ts(export, rename_all = "camelCase")]
#[allow(dead_code)]
pub struct HotspotInput {
    id: String,
    name: String,
    lat: f64,
    lng: f64,
    #[ts(optional)]
    species: Option<i64>,
    #[ts(optional)]
    checklists: Option<i64>,
    #[ts(optional)]
    original_name: Option<String>,
    #[ts(optional)]
    notes: Option<String>,
    #[ts(optional)]
    favs: Option<Vec<HotspotFav>>,
}

#[derive(TS)]
#[ts(export, rename_all = "camelCase")]
#[allow(dead_code)]
pub struct TripImportInput {
    hotspot_ids: Vec<String>,
    #[ts(optional)]
    include_notes: Option<bool>,
}

#[derive(TS)]
#[ts(export)]
#[allow(dead_code)]
pub struct HotspotNotesInput {
    notes: String,
}

#[derive(TS)]
#[ts(export)]
#[allow(dead_code)]
pub struct SpeciesFavInput {
    code: String,
}

fn cast_fav(value: &Value) -> AppResult<HotspotFav> {
    let fav = as_object(value, "fav")?;
    Ok(HotspotFav {
        name: cast_string(fav.get("name"))?,
        code: cast_string(fav.get("code"))?,
        range: cast_string(fav.get("range"))?,
        percent: cast_number(fav.get("percent"))?,
    })
}

struct NewHotspot {
    id: String,
    name: String,
    original_name: Option<String>,
    lat: f64,
    lng: f64,
    notes: Option<String>,
    species: Option<i64>,
    checklists: Option<i64>,
    deleted_at: Option<String>,
    favs: Vec<HotspotFav>,
}

impl NewHotspot {
    fn from_input(data: &Value) -> AppResult<Self> {
        let input = as_object(data, "hotspot")?;
        let favs = match input.get("favs") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items.iter().map(cast_fav).collect::<AppResult<_>>()?,
            Some(other) => vec![cast_fav(other)?],
        };
        let (Some(id), Some(name), Some(lat), Some(lng)) = (
            cast_string(input.get("id"))?,
            cast_string(input.get("name"))?,
            cast_number(input.get("lat"))?,
            cast_number(input.get("lng"))?,
        ) else {
            return Err(AppError::bad_request(
                "Hotspot id, name, lat and lng are required",
            ));
        };
        Ok(Self {
            id,
            name,
            original_name: cast_string(input.get("originalName"))?,
            lat,
            lng,
            notes: cast_string(input.get("notes"))?,
            species: cast_integer(input.get("species"))?,
            checklists: cast_integer(input.get("checklists"))?,
            deleted_at: cast_date(input.get("deletedAt"))?,
            favs,
        })
    }

    async fn insert(&self, tx: &mut Transaction<'_, Sqlite>, trip_id: &str) -> AppResult<bool> {
        let favs = SqlJson(&self.favs);
        let result = sqlx::query!(
            "INSERT INTO trip_hotspots
                (trip_id, id, name, original_name, lat, lng, notes, species, checklists, deleted_at, favs)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT (trip_id, id) DO NOTHING",
            trip_id,
            self.id,
            self.name,
            self.original_name,
            self.lat,
            self.lng,
            self.notes,
            self.species,
            self.checklists,
            self.deleted_at,
            favs
        )
        .execute(&mut **tx)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}

async fn hotspot_exists(state: &AppState, trip_id: &str, hotspot_id: &str) -> AppResult<bool> {
    let found = sqlx::query_scalar!(
        r#"SELECT 1 AS "found!: i64" FROM trip_hotspots WHERE trip_id = ? AND id = ?"#,
        trip_id,
        hotspot_id
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(found.is_some())
}

async fn add_hotspot(
    State(state): State<SharedState>,
    session: MaybeAuth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let session = session.require()?;
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;

    if let Some(Value::String(id)) = field(&data, "id")?
        && hotspot_exists(&state, &trip_id, id).await?
    {
        return Ok(empty());
    }

    let hotspot = NewHotspot::from_input(&data)?;
    let mut tx = crate::db::immediate(&state.db).await?;
    if hotspot.insert(&mut tx, &trip_id).await? {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}

async fn import_hotspots(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<TripImportResponse>> {
    let Some(Value::Array(raw_ids)) = field(&data, "hotspotIds")? else {
        return Err(AppError::bad_request("Hotspot IDs are required"));
    };
    let include_notes = truthy(field(&data, "includeNotes")?);

    let trip = load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let existing_ids = sqlx::query_scalar!(
        "SELECT id FROM trip_hotspots WHERE trip_id = ? ORDER BY seq",
        trip.id
    )
    .fetch_all(&state.db)
    .await?;
    let hotspot_ids: Vec<String> = raw_ids
        .iter()
        .filter_map(|id| id.as_str().map(str::to_string))
        .collect();

    let to_add = build_imported_hotspots(
        &state,
        &session.user_id,
        &hotspot_ids,
        &existing_ids,
        include_notes,
    )
    .await?;
    if to_add.is_empty() {
        return Ok(Json(TripImportResponse { added: 0 }));
    }

    let mut tx = crate::db::immediate(&state.db).await?;
    let mut added = 0;
    for hotspot in &to_add {
        let inserted = NewHotspot {
            id: hotspot.id.clone(),
            name: hotspot.name.clone(),
            original_name: hotspot.original_name.clone(),
            lat: hotspot.lat,
            lng: hotspot.lng,
            notes: hotspot.notes.clone(),
            species: hotspot.species,
            checklists: hotspot.checklists,
            deleted_at: hotspot.deleted_at.clone(),
            favs: hotspot.favs.clone(),
        }
        .insert(&mut tx, &trip.id)
        .await?;
        added += usize::from(inserted);
    }
    touch_trip(&mut *tx, &trip.id).await?;
    tx.commit().await?;

    Ok(Json(TripImportResponse { added }))
}

async fn remove_hotspot(
    state: &AppState,
    user_id: &str,
    trip_id: &str,
    hotspot_id: &str,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, trip_id, user_id).await?;
    let mut tx = crate::db::immediate(&state.db).await?;
    sqlx::query!(
        "DELETE FROM trip_hotspots WHERE trip_id = ? AND id = ?",
        trip_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    touch_trip(&mut *tx, trip_id).await?;
    tx.commit().await?;
    Ok(empty())
}

async fn delete_hotspot(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, hotspot_id)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    remove_hotspot(&state, &session.user_id, &trip_id, &hotspot_id).await
}

async fn delete_static_segment(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    uri: axum::http::Uri,
) -> AppResult<Json<Value>> {
    let hotspot_id = uri.path().rsplit('/').next().unwrap_or_default();
    remove_hotspot(&state, &session.user_id, &trip_id, hotspot_id).await
}

async fn translate_to_english(state: &AppState, text: &str) -> AppResult<String> {
    let auth_key = state.config.deepl_key.trim();
    if auth_key.is_empty() {
        return Err(AppError::internal(
            "DeepLError: authKey must be a non-empty string",
        ));
    }
    let server_url = if auth_key.ends_with(":fx") {
        "https://api-free.deepl.com"
    } else {
        "https://api.deepl.com"
    };
    let body = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("target_lang", "en-US")
        .append_pair("show_billed_characters", "1")
        .append_pair("text", text)
        .finish();
    let response = state
        .http
        .post(format!("{server_url}/v2/translate"))
        .header(header::AUTHORIZATION, format!("DeepL-Auth-Key {auth_key}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        let content = response.text().await.unwrap_or_default();
        return Err(AppError::internal(format!(
            "DeepL request failed with status {status}: {content}"
        )));
    }
    let data: Value = response.json().await?;
    let first = data
        .get("translations")
        .and_then(Value::as_array)
        .and_then(|translations| translations.first())
        .ok_or_else(|| AppError::internal(format!("Unexpected DeepL response: {data}")))?;
    Ok(first
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

async fn translate_name(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, hotspot_id)): Path<(String, String)>,
) -> AppResult<Json<TranslateNameResponse>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let hotspot = find_hotspot(&state.db, &trip_id, &hotspot_id)
        .await?
        .ok_or_else(|| AppError::not_found("Hotspot not found"))?;

    let original_name = hotspot.name;
    let unchanged = |original_name: String| {
        Json(TranslateNameResponse {
            original_name,
            translated_name: String::new(),
        })
    };
    if original_name.is_empty() {
        return Ok(unchanged(original_name));
    }

    let translated_name = translate_to_english(&state, &original_name).await?;
    if translated_name == original_name || translated_name.is_empty() {
        return Ok(unchanged(original_name));
    }

    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_hotspots SET name = ?, original_name = ? WHERE trip_id = ? AND id = ?",
        translated_name,
        original_name,
        trip_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;

    Ok(Json(TranslateNameResponse {
        original_name,
        translated_name,
    }))
}

async fn add_species_fav(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, hotspot_id)): Path<(String, String)>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    if find_hotspot(&state.db, &trip_id, &hotspot_id)
        .await?
        .is_none()
    {
        return Err(AppError::not_found("Hotspot not found"));
    }

    let code = cast_string(field(&data, "code")?)?;
    let fav = SqlJson(cast_fav(&data)?);
    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_hotspots SET favs = json_insert(favs, '$[#]', json(?))
        WHERE trip_id = ? AND id = ?
            AND NOT EXISTS (SELECT 1 FROM json_each(favs) WHERE json_extract(value, '$.code') IS ?)",
        fav,
        trip_id,
        hotspot_id,
        code
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}

struct SyncUpdate {
    id: Option<String>,
    species: Option<i64>,
    checklists: Option<i64>,
    lat: Option<f64>,
    lng: Option<f64>,
    name: Option<String>,
    deleted: bool,
}

impl SyncUpdate {
    fn from_input(u: &Value) -> AppResult<Self> {
        let u: HotspotSyncUpdate = parse_body(u.clone())?;
        let finite = |value: Option<&Value>| match value {
            Some(Value::Number(n)) => n.as_f64().filter(|n| n.is_finite()),
            _ => None,
        };
        let name = match &u.name {
            Some(Value::String(name)) if !name.is_empty() => Some(name.clone()),
            _ => None,
        };
        Ok(Self {
            species: finite(u.species.as_ref()).map(|n| n as i64),
            checklists: finite(u.checklists.as_ref()).map(|n| n as i64),
            lat: finite(u.lat.as_ref()),
            lng: finite(u.lng.as_ref()),
            name,
            deleted: truthy(u.deleted.as_ref()),
            id: cast_string(u.id.as_ref())?,
        })
    }
}

async fn sync_hotspots(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let updates = match field(&data, "updates")? {
        Some(Value::Array(updates)) if !updates.is_empty() => updates,
        _ => return Ok(empty()),
    };

    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;

    let now = time::now();
    let updates: Vec<SyncUpdate> = updates
        .iter()
        .map(SyncUpdate::from_input)
        .collect::<AppResult<_>>()?;

    let mut tx = crate::db::immediate(&state.db).await?;
    let mut changed = false;
    for u in &updates {
        let result = if u.deleted {
            sqlx::query!(
                "UPDATE trip_hotspots SET
                    species = COALESCE(?, species), checklists = COALESCE(?, checklists),
                    lat = COALESCE(?, lat), lng = COALESCE(?, lng), name = COALESCE(?, name),
                    deleted_at = ?
                WHERE trip_id = ? AND id = ? AND deleted_at IS NULL",
                u.species,
                u.checklists,
                u.lat,
                u.lng,
                u.name,
                now,
                trip_id,
                u.id
            )
            .execute(&mut *tx)
            .await?
        } else {
            sqlx::query!(
                "UPDATE trip_hotspots SET
                    species = COALESCE(?, species), checklists = COALESCE(?, checklists),
                    lat = COALESCE(?, lat), lng = COALESCE(?, lng), name = COALESCE(?, name),
                    deleted_at = NULL
                WHERE trip_id = ? AND id = ?",
                u.species,
                u.checklists,
                u.lat,
                u.lng,
                u.name,
                trip_id,
                u.id
            )
            .execute(&mut *tx)
            .await?
        };
        changed |= result.rows_affected() > 0;
    }
    if changed {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;

    Ok(empty())
}

async fn set_notes(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, hotspot_id)): Path<(String, String)>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let notes = field(&data, "notes")?;
    let set_notes = notes.is_some();
    let notes = cast_string(notes)?;

    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_hotspots SET notes = CASE WHEN ? THEN ? ELSE notes END
        WHERE trip_id = ? AND id = ?",
        set_notes,
        notes,
        trip_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}

async fn remove_species_fav(
    State(state): State<SharedState>,
    session: MaybeAuth,
    Path((trip_id, hotspot_id)): Path<(String, String)>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let session = session.require()?;
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    if find_hotspot(&state.db, &trip_id, &hotspot_id)
        .await?
        .is_none()
    {
        return Err(AppError::not_found("Hotspot not found"));
    }

    let code = cast_string(field(&data, "code")?)?;
    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_hotspots SET favs = (
            SELECT json_group_array(json(value) ORDER BY key) FROM json_each(favs)
            WHERE json_extract(value, '$.code') IS NOT ?
        )
        WHERE trip_id = ? AND id = ?",
        code,
        trip_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}

async fn reset_name(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, hotspot_id)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    find_hotspot(&state.db, &trip_id, &hotspot_id)
        .await?
        .ok_or_else(|| AppError::not_found("Hotspot not found"))?;

    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_hotspots SET name = COALESCE(NULLIF(original_name, ''), name), original_name = ''
        WHERE trip_id = ? AND id = ?",
        trip_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}
