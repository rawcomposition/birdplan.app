use axum::extract::{Path, State};
use axum::routing::{delete, patch, post};
use axum::{Json, Router};
use serde_json::Value;
use ts_rs::TS;

use crate::auth::{Auth, MaybeAuth};
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::js::{as_object, cast_integer, cast_number, cast_string, field};
use crate::models::trip::{load_markers, touch_trip};
use crate::participants::ensure_trip_editor;
use crate::state::SharedState;

use super::itinerary::{recalculate_legs, reset_marker_travel};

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
    let previous = load_markers(&mut *tx, &trip_id)
        .await?
        .into_iter()
        .find(|marker| marker.id == marker_id);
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
    let moved = previous.is_some_and(|marker| {
        lat.is_some_and(|lat| lat != marker.lat) || lng.is_some_and(|lng| lng != marker.lng)
    });
    let legs = if moved {
        reset_marker_travel(&mut tx, &trip_id, &marker_id).await?
    } else {
        Vec::new()
    };
    tx.commit().await?;

    recalculate_legs(&state, &trip_id, &legs).await?;
    Ok(empty())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::config::Config;
    use crate::models::itinerary::{Day, TravelData};
    use crate::models::trip::{TripRow, save_itinerary};
    use crate::session::Session;
    use crate::state::AppState;
    use crate::storage::Storage;
    use crate::time;

    async fn offline_state() -> SharedState {
        let config = Config::from_env();
        let unreachable = reqwest::Proxy::all("http://127.0.0.1:1").unwrap();
        Arc::new(AppState {
            storage: Storage::from_config(&config),
            http: reqwest::Client::builder()
                .proxy(unreachable)
                .build()
                .unwrap(),
            db: crate::db::test_pool().await,
            config,
        })
    }

    async fn insert_trip(state: &SharedState) {
        let (id, owner_id, now) = ("trip", "me", time::now());
        sqlx::query!(
            "INSERT INTO trips (id, owner_id, name, region, bounds_min_x, bounds_max_x,
                bounds_min_y, bounds_max_y, start_month, end_month, created_at, updated_at)
            VALUES (?1, ?2, 'Trip', 'US', 0, 0, 0, 0, 1, 1, ?3, ?3)",
            id,
            owner_id,
            now
        )
        .execute(&state.db)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO participants (id, trip_id, user_id, name, created_at, updated_at)
            VALUES (?1, ?2, ?3, 'Old', ?4, ?4)",
            id,
            id,
            owner_id,
            now
        )
        .execute(&state.db)
        .await
        .unwrap();
    }

    fn session() -> Session {
        Session {
            id: "session".into(),
            secret_hash: String::new(),
            user_id: "me".into(),
            expires_at: String::new(),
        }
    }

    async fn insert_marker(state: &SharedState, id: &str, lat: f64) {
        let marker = json!({ "id": id, "name": id, "lat": lat, "lng": 10 });
        let session = MaybeAuth(Some(session()));
        let result = add_marker(
            State(state.clone()),
            session,
            Path("trip".into()),
            JsonBody(marker),
        )
        .await;
        assert!(result.is_ok());
    }

    async fn update_a(state: &SharedState, data: Value) {
        let path = Path(("trip".into(), "A".into()));
        let result =
            update_marker(State(state.clone()), Auth(session()), path, JsonBody(data)).await;
        assert!(result.is_ok());
    }

    async fn itinerary(state: &SharedState) -> Vec<Day> {
        let trip = TripRow::find(&state.db, "trip").await.unwrap().unwrap();
        trip.itinerary.0
    }

    #[tokio::test]
    async fn only_a_move_recalculates_travel() {
        let state = offline_state().await;
        insert_trip(&state).await;
        for (id, lat) in [("A", 1.5), ("B", 2.5), ("C", 3.5)] {
            insert_marker(&state, id, lat).await;
        }
        let days: Vec<Day> = serde_json::from_value(json!([
            { "id": "d1", "locations": [
                { "id": "1", "type": "marker", "locationId": "A" },
                { "id": "2", "type": "marker", "locationId": "B", "travel":
                    { "time": 5, "distance": 50, "method": "walking", "locationId": "A" } },
                { "id": "3", "type": "marker", "locationId": "C", "travel":
                    { "time": 6, "distance": 60, "method": "walking", "locationId": "B" } },
            ] },
            { "id": "d2", "locations": [
                { "id": "4", "type": "marker", "locationId": "B" },
                { "id": "5", "type": "marker", "locationId": "A", "travel":
                    { "time": 7, "distance": 70, "method": "cycling", "locationId": "B",
                        "isDeleted": true } },
            ] },
        ]))
        .unwrap();
        save_itinerary(&state.db, "trip", &days).await.unwrap();

        let rename = json!({ "name": "New", "lat": 1.5, "lng": 10, "icon": "hike" });
        update_a(&state, rename).await;
        assert_eq!(itinerary(&state).await, days);

        update_a(&state, json!({ "lat": 1.6 })).await;
        let markers = load_markers(&state.db, "trip").await.unwrap();
        assert_eq!((markers[0].lat, markers[0].lng), (1.6, 10.0));
        let moved = itinerary(&state).await;
        assert_eq!(moved[0].locations[1].travel, None);
        assert_eq!(moved[0].locations[2], days[0].locations[2]);
        assert_eq!(
            moved[1].locations[1].travel,
            Some(TravelData {
                time: None,
                distance: None,
                method: Some("cycling".into()),
                location_id: Some("B".into()),
                is_deleted: Some(true),
            })
        );
    }
}
