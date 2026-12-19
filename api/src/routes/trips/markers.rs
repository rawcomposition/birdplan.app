use axum::extract::{Path, State};
use axum::routing::{delete, patch, post};
use axum::{Json, Router};
use serde_json::Value;
use ts_rs::TS;

use crate::auth::{Auth, MaybeAuth};
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::js::{as_object, cast_integer, cast_number, cast_string, field};
use crate::models::trip::touch_trip;
use crate::participants::ensure_trip_editor;
use crate::state::SharedState;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", post(add_marker))
        .route("/{marker_id}", delete(delete_marker).patch(update_marker))
        .route("/{marker_id}/notes", patch(set_notes))
}

struct NewMarker {
    id: String,
    name: String,
    lat: f64,
    lng: f64,
    notes: Option<String>,
    icon: Option<String>,
    place_id: Option<String>,
    place_type: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
}

impl NewMarker {
    fn from_input(data: &Value) -> AppResult<Self> {
        let input = as_object(data, "marker")?;
        let (Some(id), Some(name), Some(lat), Some(lng)) = (
            cast_string(input.get("id"))?,
            cast_string(input.get("name"))?,
            cast_number(input.get("lat"))?,
            cast_number(input.get("lng"))?,
        ) else {
            return Err(AppError::bad_request(
                "Marker id, name, lat and lng are required",
            ));
        };
        Ok(Self {
            id,
            name,
            lat,
            lng,
            notes: cast_string(input.get("notes"))?,
            icon: cast_string(input.get("icon"))?,
            place_id: cast_string(input.get("placeId"))?,
            place_type: cast_string(input.get("placeType"))?,
            osm_type: cast_string(input.get("osmType"))?,
            osm_id: cast_integer(input.get("osmId"))?,
        })
    }
}

async fn marker_exists(state: &SharedState, trip_id: &str, marker_id: &str) -> AppResult<bool> {
    let found = sqlx::query_scalar!(
        r#"SELECT 1 AS "found!: i64" FROM trip_markers WHERE trip_id = ? AND id = ?"#,
        trip_id,
        marker_id
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(found.is_some())
}

async fn add_marker(
    State(state): State<SharedState>,
    session: MaybeAuth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let session = session.require()?;
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;

    if let Some(Value::String(id)) = field(&data, "id")?
        && marker_exists(&state, &trip_id, id).await?
    {
        return Ok(empty());
    }

    let marker = NewMarker::from_input(&data)?;
    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "INSERT INTO trip_markers
            (trip_id, id, name, lat, lng, notes, icon, place_id, place_type, osm_type, osm_id)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT (trip_id, id) DO NOTHING",
        trip_id,
        marker.id,
        marker.name,
        marker.lat,
        marker.lng,
        marker.notes,
        marker.icon,
        marker.place_id,
        marker.place_type,
        marker.osm_type,
        marker.osm_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}

async fn delete_marker(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, marker_id)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let mut tx = crate::db::immediate(&state.db).await?;
    sqlx::query!(
        "DELETE FROM trip_markers WHERE trip_id = ? AND id = ?",
        trip_id,
        marker_id
    )
    .execute(&mut *tx)
    .await?;
    touch_trip(&mut *tx, &trip_id).await?;
    tx.commit().await?;
    Ok(empty())
}

async fn set_notes(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, marker_id)): Path<(String, String)>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let notes = field(&data, "notes")?;
    let set_notes = notes.is_some();
    let notes = cast_string(notes)?;

    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_markers SET notes = CASE WHEN ? THEN ? ELSE notes END
        WHERE trip_id = ? AND id = ?",
        set_notes,
        notes,
        trip_id,
        marker_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}

#[derive(TS)]
#[ts(export)]
#[allow(dead_code)]
pub struct MarkerUpdateInput {
    name: String,
    lat: f64,
    lng: f64,
    icon: String,
}

async fn update_marker(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, marker_id)): Path<(String, String)>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let name = cast_string(field(&data, "name")?)?;
    let lat = cast_number(field(&data, "lat")?)?;
    let lng = cast_number(field(&data, "lng")?)?;
    let icon = field(&data, "icon")?;
    let set_icon = icon.is_some();
    let icon = cast_string(icon)?;

    let mut tx = crate::db::immediate(&state.db).await?;
    let result = sqlx::query!(
        "UPDATE trip_markers SET
            name = COALESCE(?, name), lat = COALESCE(?, lat), lng = COALESCE(?, lng),
            icon = CASE WHEN ? THEN ? ELSE icon END
        WHERE trip_id = ? AND id = ?",
        name,
        lat,
        lng,
        set_icon,
        icon,
        trip_id,
        marker_id
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        touch_trip(&mut *tx, &trip_id).await?;
    }
    tx.commit().await?;
    Ok(empty())
}
