use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{patch, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as SqlJson;
use sqlx::{Sqlite, SqliteExecutor, Transaction};
use ts_rs::TS;

use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::itinerary::{
    self, Leg, apply_leg_travel, densify_itinerary, fetch_leg_travel, update_day_travel_times,
};
use crate::js::{
    cast_string, null_property_error, parse_body, parse_object, primitive_to_string, to_number,
};
use crate::models::itinerary::{Day, ItineraryLocation, TravelData, TravelDataExport};
use crate::models::trip::{CustomMarker, Hotspot, load_hotspots, load_markers, save_itinerary};
use crate::participants::load_editable_trip;
use crate::state::SharedState;

const MAX_EDIT_ATTEMPTS: usize = 3;
const TRAVEL_METHODS: [&str; 3] = ["walking", "driving", "cycling"];

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/reorder-days", patch(reorder_days))
        .route("/{day_id}/move-location", patch(move_location))
        .route("/{day_id}/reorder-locations", patch(reorder_locations))
        .route("/{day_id}/notes", patch(notes))
        .route("/{day_id}/remove-location", patch(remove_location))
        .route("/{day_id}/remove-travel-time", patch(remove_travel_time))
        .route("/{day_id}/set-notes", patch(set_notes))
        .route("/{day_id}/add-location", post(add_location))
        .route("/{day_id}/calc-travel-time", patch(calc_travel_time))
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ItineraryResponse {
    pub itinerary: Vec<Day>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReorderDaysInput {
    #[serde(default)]
    #[ts(type = "string[]")]
    pub ids: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub day_ids: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoveLocationInput {
    #[serde(default)]
    #[ts(type = "string")]
    pub id: Option<Value>,
    #[serde(default)]
    #[ts(type = "string")]
    pub to_day_id: Option<Value>,
    #[serde(default)]
    #[ts(type = "number")]
    pub index: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub day_ids: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReorderLocationsInput {
    #[serde(default)]
    #[ts(type = "string[]")]
    pub ids: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItineraryNotesInput {
    #[serde(default, deserialize_with = "crate::json::present")]
    #[ts(type = "string")]
    pub notes: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub day_ids: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoveLocationInput {
    #[serde(default)]
    #[ts(type = "string")]
    pub id: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AddLocationInput {
    #[serde(default, rename = "type")]
    #[ts(type = "\"hotspot\" | \"marker\"")]
    pub kind: Option<Value>,
    #[serde(default)]
    #[ts(type = "string")]
    pub location_id: Option<Value>,
    #[serde(default)]
    #[ts(type = "string")]
    pub id: Option<Value>,
    #[serde(default)]
    #[ts(optional, as = "Option<TravelDataExport>")]
    pub travel: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub day_ids: Option<Value>,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalcTravelTimeInput {
    #[serde(default)]
    #[ts(type = "string")]
    pub id: Option<Value>,
    #[serde(default)]
    #[ts(type = "\"walking\" | \"driving\" | \"cycling\"")]
    pub method: Option<Value>,
}

fn required<T>(data: Option<T>) -> AppResult<T> {
    data.ok_or_else(null_property_error)
}

fn str_eq(value: Option<&Value>, other: &str) -> bool {
    matches!(value, Some(Value::String(value)) if value == other)
}

fn day_ids(value: Option<&Value>) -> Option<Vec<String>> {
    let ids = value?.as_array()?;
    Some(
        ids.iter()
            .map(|id| cast_string(Some(id)).ok().flatten().unwrap_or_default())
            .collect(),
    )
}

fn insert_position(index: Option<&Value>) -> usize {
    let index = to_number(index).trunc();
    if index.is_nan() || index <= 0.0 {
        0
    } else {
        index as usize
    }
}

fn same_value_zero(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(_) | Value::Array(_), _) | (_, Value::Object(_) | Value::Array(_)) => false,
        _ => a == b,
    }
}

fn distinct_count(values: &[Value]) -> usize {
    values
        .iter()
        .enumerate()
        .filter(|(index, value)| !values[..*index].iter().any(|v| same_value_zero(v, value)))
        .count()
}

fn reorder_days_by_ids(days: &[Day], ids: Option<&Value>) -> Option<Vec<Day>> {
    let ids = ids?.as_array()?;
    let is_same_set = ids.len() == days.len()
        && distinct_count(ids) == days.len()
        && days
            .iter()
            .all(|day| ids.iter().any(|id| str_eq(Some(id), &day.id)));
    if !is_same_set {
        return None;
    }
    Some(
        ids.iter()
            .filter_map(|id| days.iter().find(|day| str_eq(Some(id), &day.id)).cloned())
            .collect(),
    )
}

fn reorder_locations_by_ids(
    locations: &[ItineraryLocation],
    ids: Option<&Value>,
) -> AppResult<Vec<ItineraryLocation>> {
    let mismatch = || AppError::bad_request("ids must match the day's locations");
    let not_a_function = || AppError::internal("data.ids.map is not a function");
    match ids {
        Some(Value::Array(ids)) => {
            let is_same_set = ids.len() == locations.len()
                && locations
                    .iter()
                    .all(|location| ids.iter().any(|id| str_eq(Some(id), &location.id)));
            if !is_same_set {
                return Err(mismatch());
            }
            Ok(ids
                .iter()
                .filter_map(|id| {
                    locations
                        .iter()
                        .find(|location| str_eq(Some(id), &location.id))
                        .cloned()
                })
                .collect())
        }
        Some(Value::String(ids)) => {
            let is_same_set = ids.encode_utf16().count() == locations.len()
                && locations
                    .iter()
                    .all(|location| ids.contains(location.id.as_str()));
            Err(if is_same_set {
                not_a_function()
            } else {
                mismatch()
            })
        }
        Some(Value::Object(ids))
            if ids.get("length").and_then(Value::as_f64) == Some(locations.len() as f64) =>
        {
            Err(not_a_function())
        }
        _ => Err(mismatch()),
    }
}

#[derive(Debug, PartialEq)]
enum MoveError {
    DayNotFound,
    LocationNotFound,
    Conflict,
}

impl From<MoveError> for AppError {
    fn from(err: MoveError) -> Self {
        match err {
            MoveError::DayNotFound => AppError::not_found("Day not found"),
            MoveError::LocationNotFound => AppError::not_found("Location not found"),
            MoveError::Conflict => AppError::new(
                StatusCode::CONFLICT,
                "The itinerary changed. Please try again.",
            ),
        }
    }
}

fn move_location_between_days(
    existing: &[Day],
    day_ids: Option<&[String]>,
    day_id: &str,
    id: Option<&Value>,
    to_day_id: Option<&str>,
    position: usize,
) -> Result<Vec<Day>, MoveError> {
    let itinerary = densify_itinerary(existing, day_ids);
    let from_day = itinerary.iter().find(|day| day.id == day_id);
    let to_day = to_day_id.and_then(|to| itinerary.iter().find(|day| day.id == to));
    let (Some(from_day), Some(_), Some(to_day_id)) = (from_day, to_day, to_day_id) else {
        return Err(MoveError::DayNotFound);
    };

    let location = from_day
        .locations
        .iter()
        .find(|location| str_eq(id, &location.id))
        .ok_or(MoveError::LocationNotFound)?;

    let mut days = existing.to_vec();
    let missing_days = &itinerary[existing.len()..];
    if missing_days.iter().any(|day| day.id == to_day_id)
        && !days
            .iter()
            .any(|day| missing_days.iter().any(|missing| missing.id == day.id))
    {
        days.extend_from_slice(missing_days);
    }

    let can_move = days
        .iter()
        .any(|day| day.id == day_id && day.locations.iter().any(|it| it.id == location.id))
        && days.iter().any(|day| day.id == to_day_id);
    if !can_move {
        return Err(MoveError::Conflict);
    }

    let moved = ItineraryLocation {
        travel: None,
        ..location.clone()
    };
    for day in &mut days {
        if day.id == day_id {
            day.locations.retain(|it| it.id != moved.id);
        } else if day.id == to_day_id {
            let index = position.min(day.locations.len());
            day.locations.insert(index, moved.clone());
        }
    }
    Ok(days)
}

fn apply_travel_updates(days: &mut [Day], updated_days: &[Day]) {
    for updated in updated_days {
        for day in days.iter_mut().filter(|day| day.id == updated.id) {
            let same_stops = day
                .locations
                .iter()
                .map(|it| &it.id)
                .eq(updated.locations.iter().map(|it| &it.id));
            if same_stops {
                for (location, updated) in day.locations.iter_mut().zip(&updated.locations) {
                    location.travel = updated.travel.clone();
                }
            }
        }
    }
}

fn ensure_travel_method(method: Option<&str>) -> AppResult<()> {
    match method {
        Some(method) if !method.is_empty() && !TRAVEL_METHODS.contains(&method) => Err(
            AppError::bad_request("method must be walking, driving or cycling"),
        ),
        _ => Ok(()),
    }
}

fn mark_travel_deleted(days: &mut [Day], day_id: &str, location_id: &str) -> bool {
    let matched = days.iter().any(|day| day.id == day_id)
        && days
            .iter()
            .any(|day| day.locations.iter().any(|it| it.id == location_id));
    if !matched {
        return false;
    }
    for day in days.iter_mut().filter(|day| day.id == day_id) {
        for location in day.locations.iter_mut().filter(|it| it.id == location_id) {
            location
                .travel
                .get_or_insert_with(TravelData::default)
                .is_deleted = Some(true);
        }
    }
    true
}

fn find_day<'a>(days: &'a [Day], day_id: &str) -> AppResult<&'a Day> {
    days.iter()
        .find(|day| day.id == day_id)
        .ok_or_else(|| AppError::not_found("Day not found"))
}

async fn find_itinerary(db: impl SqliteExecutor<'_>, trip_id: &str) -> AppResult<Option<Vec<Day>>> {
    let itinerary = sqlx::query_scalar!(
        r#"SELECT itinerary AS "itinerary: SqlJson<Vec<Day>>" FROM trips WHERE id = ?"#,
        trip_id
    )
    .fetch_optional(db)
    .await?;
    Ok(itinerary.map(|itinerary| itinerary.0))
}

async fn current_itinerary(db: impl SqliteExecutor<'_>, trip_id: &str) -> AppResult<Vec<Day>> {
    find_itinerary(db, trip_id)
        .await?
        .ok_or_else(|| AppError::not_found("Trip not found"))
}

async fn trip_places(
    state: &SharedState,
    trip_id: &str,
) -> AppResult<(Vec<Hotspot>, Vec<CustomMarker>)> {
    let hotspots = load_hotspots(&state.db, trip_id).await?;
    let markers = load_markers(&state.db, trip_id).await?;
    Ok((hotspots, markers))
}

fn has_moved(id: &str, before: &[CustomMarker], after: &[CustomMarker]) -> bool {
    before.iter().filter(|it| it.id == id).any(|old| {
        after
            .iter()
            .any(|new| new.id == id && (new.lat, new.lng) != (old.lat, old.lng))
    })
}

pub(super) async fn reset_marker_travel(
    tx: &mut Transaction<'_, Sqlite>,
    trip_id: &str,
    marker_id: &str,
) -> AppResult<Vec<Leg>> {
    let current = current_itinerary(&mut **tx, trip_id).await?;
    let mut itinerary = current.clone();
    let legs = itinerary::reset_marker_travel(&mut itinerary, marker_id);
    if itinerary != current {
        save_itinerary(&mut **tx, trip_id, &itinerary).await?;
    }
    Ok(legs)
}

pub(super) async fn recalculate_legs(
    state: &SharedState,
    trip_id: &str,
    legs: &[Leg],
) -> AppResult<()> {
    if legs.is_empty() {
        return Ok(());
    }
    let (hotspots, markers) = trip_places(state, trip_id).await?;
    let fetches = legs
        .iter()
        .map(|leg| fetch_leg_travel(state, &hotspots, &markers, leg));
    let travel = futures::future::join_all(fetches).await;

    let mut tx = crate::db::immediate(&state.db).await?;
    let Some(current) = find_itinerary(&mut *tx, trip_id).await? else {
        return Ok(());
    };
    let current_markers = load_markers(&mut *tx, trip_id).await?;
    let mut itinerary = current.clone();
    for (leg, travel) in legs.iter().zip(&travel) {
        if ![&leg.from_id, &leg.to_id]
            .iter()
            .any(|id| has_moved(id, &markers, &current_markers))
        {
            apply_leg_travel(&mut itinerary, leg, travel.as_ref());
        }
    }
    if itinerary != current {
        save_itinerary(&mut *tx, trip_id, &itinerary).await?;
        tx.commit().await?;
    }
    Ok(())
}

async fn edit_day_locations(
    state: &SharedState,
    trip_id: &str,
    day_id: &str,
    day_ids: Option<&[String]>,
    mut existing: Vec<Day>,
    edit: impl Fn(&Day) -> AppResult<Vec<ItineraryLocation>>,
) -> AppResult<Vec<Day>> {
    for _ in 0..MAX_EDIT_ATTEMPTS {
        let itinerary = densify_itinerary(&existing, day_ids);
        let day = find_day(&itinerary, day_id)?.clone();
        let locations = edit(&day)?;
        let (hotspots, markers) = trip_places(state, trip_id).await?;
        let edited = Day {
            locations,
            ..day.clone()
        };
        let updated = update_day_travel_times(state, &itinerary, &hotspots, &markers, edited).await;

        let mut tx = crate::db::immediate(&state.db).await?;
        let current = current_itinerary(&mut *tx, trip_id).await?;
        let mut itinerary = densify_itinerary(&current, day_ids);
        let unchanged_day = itinerary
            .iter_mut()
            .find(|it| it.id == day_id && it.locations == day.locations);
        if let Some(unchanged_day) = unchanged_day {
            unchanged_day.locations = updated.locations;
            save_itinerary(&mut *tx, trip_id, &itinerary).await?;
            tx.commit().await?;
            return Ok(itinerary);
        }
        existing = current;
    }
    Err(MoveError::Conflict.into())
}

async fn reorder_days(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<ItineraryResponse>> {
    let data: ReorderDaysInput = parse_body(body)?;
    load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let day_ids = day_ids(data.day_ids.as_ref());

    let mut tx = crate::db::immediate(&state.db).await?;
    let existing = current_itinerary(&mut *tx, &trip_id).await?;
    let days = densify_itinerary(&existing, day_ids.as_deref());
    let itinerary = reorder_days_by_ids(&days, data.ids.as_ref())
        .ok_or_else(|| AppError::bad_request("ids must match the trip's days"))?;
    save_itinerary(&mut *tx, &trip_id, &itinerary).await?;
    tx.commit().await?;

    Ok(Json(ItineraryResponse { itinerary }))
}

async fn move_location(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<ItineraryResponse>> {
    let data: MoveLocationInput = parse_body(body)?;
    if str_eq(data.to_day_id.as_ref(), &day_id) {
        return Err(AppError::bad_request("Location is already on that day"));
    }
    load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let day_ids = day_ids(data.day_ids.as_ref());
    let to_day_id = data.to_day_id.as_ref().and_then(Value::as_str);

    let mut tx = crate::db::immediate(&state.db).await?;
    let existing = current_itinerary(&mut *tx, &trip_id).await?;
    let moved = move_location_between_days(
        &existing,
        day_ids.as_deref(),
        &day_id,
        data.id.as_ref(),
        to_day_id,
        insert_position(data.index.as_ref()),
    )?;
    save_itinerary(&mut *tx, &trip_id, &moved).await?;
    tx.commit().await?;

    let Some(itinerary) = find_itinerary(&state.db, &trip_id).await? else {
        return Ok(Json(ItineraryResponse { itinerary: vec![] }));
    };
    let (hotspots, markers) = trip_places(&state, &trip_id).await?;
    let moved_days = itinerary
        .iter()
        .filter(|day| day.id == day_id || Some(day.id.as_str()) == to_day_id)
        .cloned()
        .map(|day| update_day_travel_times(&state, &itinerary, &hotspots, &markers, day));
    let updated_days = futures::future::join_all(moved_days).await;
    if updated_days.iter().all(|day| day.locations.is_empty()) {
        return Ok(Json(ItineraryResponse { itinerary }));
    }

    let mut tx = crate::db::immediate(&state.db).await?;
    let Some(mut itinerary) = find_itinerary(&mut *tx, &trip_id).await? else {
        return Ok(Json(ItineraryResponse { itinerary: vec![] }));
    };
    apply_travel_updates(&mut itinerary, &updated_days);
    save_itinerary(&mut *tx, &trip_id, &itinerary).await?;
    tx.commit().await?;

    Ok(Json(ItineraryResponse { itinerary }))
}

async fn reorder_locations(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: Option<ReorderLocationsInput> = parse_object(body)?;
    let trip = load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let edit = |day: &Day| {
        let data = required(data.as_ref())?;
        reorder_locations_by_ids(&day.locations, data.ids.as_ref())
    };
    edit_day_locations(&state, &trip_id, &day_id, None, trip.itinerary.0, edit).await?;
    Ok(empty())
}

async fn notes(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: Option<ItineraryNotesInput> = parse_object(body)?;
    load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let data = required(data)?;
    let notes = match &data.notes {
        Some(notes) => Some(cast_string(Some(notes))?),
        None => None,
    };

    let mut tx = crate::db::immediate(&state.db).await?;
    let Some(mut itinerary) = find_itinerary(&mut *tx, &trip_id).await? else {
        return Ok(empty());
    };
    let Some(day) = itinerary.iter_mut().find(|day| day.id == day_id) else {
        return Ok(empty());
    };
    if let Some(notes) = notes {
        day.notes = notes;
    }
    save_itinerary(&mut *tx, &trip_id, &itinerary).await?;
    tx.commit().await?;
    Ok(empty())
}

async fn remove_location(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: Option<RemoveLocationInput> = parse_object(body)?;
    let trip = load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let edit = |day: &Day| {
        if day.locations.is_empty() {
            return Ok(Vec::new());
        }
        let data = required(data.as_ref())?;
        Ok(day
            .locations
            .iter()
            .filter(|it| !str_eq(data.id.as_ref(), &it.id))
            .cloned()
            .collect())
    };
    edit_day_locations(&state, &trip_id, &day_id, None, trip.itinerary.0, edit).await?;
    Ok(empty())
}

async fn remove_travel_time(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: Option<RemoveLocationInput> = parse_object(body)?;
    let trip = load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    find_day(&trip.itinerary.0, &day_id)?;
    let data = required(data)?;
    let Some(location_id) = cast_string(data.id.as_ref())? else {
        return Ok(empty());
    };

    let mut tx = crate::db::immediate(&state.db).await?;
    let Some(mut itinerary) = find_itinerary(&mut *tx, &trip_id).await? else {
        return Ok(empty());
    };
    if mark_travel_deleted(&mut itinerary, &day_id, &location_id) {
        save_itinerary(&mut *tx, &trip_id, &itinerary).await?;
        tx.commit().await?;
    }
    Ok(empty())
}

async fn set_notes(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<ItineraryResponse>> {
    let data: ItineraryNotesInput = parse_body(body)?;
    load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let day_ids = day_ids(data.day_ids.as_ref());

    let mut tx = crate::db::immediate(&state.db).await?;
    let existing = current_itinerary(&mut *tx, &trip_id).await?;
    let mut itinerary = densify_itinerary(&existing, day_ids.as_deref());
    find_day(&itinerary, &day_id)?;
    let notes = cast_string(data.notes.as_ref())?;
    for day in itinerary.iter_mut().filter(|day| day.id == day_id) {
        day.notes = notes.clone();
    }
    save_itinerary(&mut *tx, &trip_id, &itinerary).await?;
    tx.commit().await?;

    Ok(Json(ItineraryResponse { itinerary }))
}

async fn add_location(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<ItineraryResponse>> {
    let data: AddLocationInput = parse_body(body)?;
    let trip = load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let day_ids = day_ids(data.day_ids.as_ref());
    let edit = |day: &Day| {
        let travel = match data.travel.clone() {
            Some(Value::Null) | None => None,
            Some(travel) => Some(serde_json::from_value::<TravelData>(travel)?),
        };
        ensure_travel_method(travel.as_ref().and_then(|t| t.method.as_deref()))?;
        let mut locations = day.locations.clone();
        locations.push(ItineraryLocation {
            id: cast_string(data.id.as_ref())?.unwrap_or_default(),
            kind: cast_string(data.kind.as_ref())?.unwrap_or_default(),
            location_id: cast_string(data.location_id.as_ref())?.unwrap_or_default(),
            travel,
        });
        Ok(locations)
    };
    let itinerary = edit_day_locations(
        &state,
        &trip_id,
        &day_id,
        day_ids.as_deref(),
        trip.itinerary.0,
        edit,
    )
    .await?;

    Ok(Json(ItineraryResponse { itinerary }))
}

async fn calc_travel_time(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path((trip_id, day_id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: Option<CalcTravelTimeInput> = parse_object(body)?;
    let trip = load_editable_trip(&state.db, &trip_id, &session.user_id).await?;
    let edit = |day: &Day| {
        if day.locations.is_empty() {
            return Ok(Vec::new());
        }
        let data = required(data.as_ref())?;
        let method = primitive_to_string(data.method.as_ref());
        ensure_travel_method(method.as_deref())?;
        Ok(day
            .locations
            .iter()
            .map(|location| {
                if !str_eq(data.id.as_ref(), &location.id) {
                    return location.clone();
                }
                ItineraryLocation {
                    travel: Some(TravelData {
                        method: method.clone(),
                        time: Some(0.0),
                        distance: Some(0.0),
                        location_id: Some(String::new()),
                        is_deleted: location.travel.as_ref().and_then(|t| t.is_deleted),
                    }),
                    ..location.clone()
                }
            })
            .collect())
    };
    edit_day_locations(&state, &trip_id, &day_id, None, trip.itinerary.0, edit).await?;
    Ok(empty())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::config::Config;
    use crate::state::AppState;
    use crate::storage::Storage;

    fn location(id: &str, location_id: &str) -> ItineraryLocation {
        ItineraryLocation {
            id: id.into(),
            kind: "hotspot".into(),
            location_id: location_id.into(),
            travel: None,
        }
    }

    fn day(id: &str, locations: &[(&str, &str)]) -> Day {
        Day {
            id: id.into(),
            notes: None,
            locations: locations
                .iter()
                .map(|(id, location_id)| location(id, location_id))
                .collect(),
        }
    }

    fn travel(from: &str, method: &str, distance: f64, time: f64) -> Option<TravelData> {
        Some(TravelData {
            time: Some(time),
            distance: Some(distance),
            method: Some(method.into()),
            location_id: Some(from.into()),
            is_deleted: None,
        })
    }

    fn ids(day: &Day) -> Vec<&str> {
        day.locations.iter().map(|it| it.id.as_str()).collect()
    }

    fn itinerary() -> Vec<Day> {
        let mut d1 = day("d1", &[("a", "LA"), ("b", "LB"), ("c", "LC")]);
        d1.locations[1].travel = travel("LA", "driving", 10.0, 5.0);
        vec![d1, day("d2", &[("x", "LX"), ("y", "LY")])]
    }

    fn mv(days: &[Day], id: &str, to: &str, index: Value) -> Result<Vec<Day>, MoveError> {
        move_location_between_days(
            days,
            None,
            "d1",
            Some(&json!(id)),
            Some(to),
            insert_position(Some(&index)),
        )
    }

    #[test]
    fn moves_across_days_at_position_without_travel() {
        let days = mv(&itinerary(), "b", "d2", json!(1)).unwrap();
        assert_eq!(ids(&days[0]), vec!["a", "c"]);
        assert_eq!(ids(&days[1]), vec!["x", "b", "y"]);
        assert_eq!(days[1].locations[1].travel, None);
    }

    #[test]
    fn move_index_is_clamped_and_truncated() {
        let end = mv(&itinerary(), "a", "d2", json!(99)).unwrap();
        assert_eq!(ids(&end[1]), vec!["x", "y", "a"]);
        let negative = mv(&itinerary(), "a", "d2", json!(-3)).unwrap();
        assert_eq!(ids(&negative[1]), vec!["a", "x", "y"]);
        let fraction = mv(&itinerary(), "a", "d2", json!(1.9)).unwrap();
        assert_eq!(ids(&fraction[1]), vec!["x", "a", "y"]);
        let text = mv(&itinerary(), "a", "d2", json!("2")).unwrap();
        assert_eq!(ids(&text[1]), vec!["x", "y", "a"]);
        assert_eq!(insert_position(None), 0);
        assert_eq!(insert_position(Some(&json!("abc"))), 0);
    }

    #[test]
    fn moves_to_a_day_that_already_has_the_place() {
        let mut days = itinerary();
        days[1].locations.push(location("z", "LA"));
        let moved = mv(&days, "a", "d2", json!(0)).unwrap();
        assert_eq!(ids(&moved[0]), vec!["b", "c"]);
        assert_eq!(ids(&moved[1]), vec!["a", "x", "y", "z"]);
    }

    #[test]
    fn move_creates_missing_target_day() {
        let day_ids: Vec<String> = ["d1", "d2", "d3"].map(String::from).to_vec();
        let days = move_location_between_days(
            &itinerary(),
            Some(&day_ids),
            "d1",
            Some(&json!("a")),
            Some("d3"),
            0,
        )
        .unwrap();
        assert_eq!(days.len(), 3);
        assert_eq!(ids(&days[2]), vec!["a"]);
        assert_eq!(ids(&days[0]), vec!["b", "c"]);
    }

    #[test]
    fn move_leaves_missing_days_out_when_target_exists() {
        let day_ids: Vec<String> = ["d1", "d2", "d3"].map(String::from).to_vec();
        let days = move_location_between_days(
            &itinerary(),
            Some(&day_ids),
            "d1",
            Some(&json!("a")),
            Some("d2"),
            0,
        )
        .unwrap();
        assert_eq!(days.len(), 2);
    }

    #[test]
    fn move_errors() {
        assert_eq!(
            mv(&itinerary(), "a", "nope", json!(0)),
            Err(MoveError::DayNotFound)
        );
        assert_eq!(
            mv(&itinerary(), "zzz", "d2", json!(0)),
            Err(MoveError::LocationNotFound)
        );
        assert_eq!(
            move_location_between_days(&itinerary(), None, "d1", Some(&json!(1)), Some("d2"), 0),
            Err(MoveError::LocationNotFound)
        );
    }

    #[test]
    fn move_conflicts_when_missing_days_cannot_be_added() {
        let day_ids: Vec<String> = ["d1", "d2", "d3", "d1"].map(String::from).to_vec();
        assert_eq!(
            move_location_between_days(
                &itinerary(),
                Some(&day_ids),
                "d1",
                Some(&json!("a")),
                Some("d3"),
                0,
            ),
            Err(MoveError::Conflict)
        );
    }

    #[test]
    fn reorders_locations_only_with_same_ids() {
        let locations = itinerary()[0].locations.clone();
        let reordered =
            reorder_locations_by_ids(&locations, Some(&json!(["c", "a", "b"]))).unwrap();
        let order: Vec<&str> = reordered.iter().map(|it| it.id.as_str()).collect();
        assert_eq!(order, vec!["c", "a", "b"]);
        for ids in [
            json!(["c", "a", "zzz"]),
            json!(["c", "a"]),
            json!(null),
            json!("ab"),
            json!(3),
        ] {
            let err = reorder_locations_by_ids(&locations, Some(&ids)).unwrap_err();
            assert!(
                matches!(err, AppError::Http { status, .. } if status == StatusCode::BAD_REQUEST)
            );
        }
        assert!(matches!(
            reorder_locations_by_ids(&locations, Some(&json!("abc"))),
            Err(AppError::Internal(_))
        ));
    }

    #[test]
    fn reorders_days_only_with_same_ids() {
        let days = itinerary();
        let reordered = reorder_days_by_ids(&days, Some(&json!(["d2", "d1"]))).unwrap();
        assert_eq!(reordered[0].id, "d2");
        assert!(reorder_days_by_ids(&days, Some(&json!(["d2", "d3"]))).is_none());
        assert!(reorder_days_by_ids(&days, Some(&json!(["d2", "d1", "d1"]))).is_none());
        assert!(reorder_days_by_ids(&days, Some(&json!(["d2", "d1", 1]))).is_none());
        assert!(reorder_days_by_ids(&days, None).is_none());
    }

    #[test]
    fn marks_travel_deleted_and_creates_travel() {
        let mut days = itinerary();
        assert!(mark_travel_deleted(&mut days, "d1", "a"));
        assert_eq!(
            days[0].locations[0].travel,
            Some(TravelData {
                is_deleted: Some(true),
                ..TravelData::default()
            })
        );
        assert_eq!(
            days[0].locations[1].travel.as_ref().unwrap().is_deleted,
            None
        );
        assert!(mark_travel_deleted(&mut days, "d1", "b"));
        assert_eq!(
            days[0].locations[1].travel.as_ref().unwrap().distance,
            Some(10.0)
        );
        let before = days.clone();
        assert!(mark_travel_deleted(&mut days, "d1", "x"));
        assert_eq!(days, before);
        assert!(!mark_travel_deleted(&mut days, "nope", "a"));
        assert!(!mark_travel_deleted(&mut days, "d1", "nope"));
    }

    #[test]
    fn applies_travel_updates_to_days_with_the_same_stops() {
        let mut days = itinerary();
        let mut updated = days[0].clone();
        updated.locations[1].travel = None;
        updated.locations[2].travel = travel("LB", "walking", 1.0, 2.0);
        let mut gone = updated.clone();
        gone.id = "gone".into();
        apply_travel_updates(&mut days, &[updated.clone(), gone]);
        assert_eq!(days[0].locations[0].travel, None);
        assert_eq!(days[0].locations[1].travel, None);
        assert_eq!(
            days[0].locations[2].travel,
            travel("LB", "walking", 1.0, 2.0)
        );

        let mut reordered = itinerary();
        reordered[0].locations.swap(1, 2);
        let before = reordered.clone();
        apply_travel_updates(&mut reordered, &[updated]);
        assert_eq!(reordered, before);
    }

    #[test]
    fn detects_markers_moved_by_another_request() {
        let markers = |lat: f64| -> Vec<CustomMarker> {
            serde_json::from_value(json!([
                { "id": "M", "name": "", "lat": lat, "lng": 2 },
                { "id": "N", "name": "", "lat": 1, "lng": 2 },
            ]))
            .unwrap()
        };
        assert!(has_moved("M", &markers(1.0), &markers(1.5)));
        assert!(!has_moved("N", &markers(1.0), &markers(1.5)));
        assert!(!has_moved("M", &markers(1.0), &markers(1.0)));
        assert!(!has_moved("M", &markers(1.0), &[]));
    }

    #[test]
    fn travel_method_must_be_a_mapbox_profile() {
        for method in [
            None,
            Some(""),
            Some("walking"),
            Some("driving"),
            Some("cycling"),
        ] {
            assert!(ensure_travel_method(method).is_ok(), "{method:?}");
        }
        assert!(ensure_travel_method(Some("../../x?")).is_err());
    }

    #[tokio::test]
    async fn remove_recalculates_travel_from_new_neighbour() {
        let config = Config::from_env();
        let state = AppState {
            storage: Storage::from_config(&config),
            http: reqwest::Client::new(),
            db: crate::db::test_pool().await,
            config,
        };
        let mut d1 = day("d1", &[("a", "LA"), ("b", "LB"), ("c", "LC"), ("d", "LC")]);
        d1.locations[0].travel = travel("LZ", "walking", 9.0, 9.0);
        d1.locations[1].travel = travel("LA", "walking", 1.0, 1.0);
        d1.locations[2].travel = travel("LB", "walking", 2.0, 2.0);
        let mut d2 = day("d2", &[("e", "LA"), ("f", "LC")]);
        d2.locations[1].travel = travel("LA", "walking", 7.0, 4.0);
        let itinerary = vec![d1.clone(), d2];

        let remaining = Day {
            locations: d1.locations.into_iter().filter(|it| it.id != "b").collect(),
            ..d1
        };
        let updated =
            update_day_travel_times(&Arc::new(state), &itinerary, &[], &[], remaining).await;
        assert_eq!(ids(&updated), vec!["a", "c", "d"]);
        assert_eq!(updated.locations[0].travel, None);
        assert_eq!(
            updated.locations[1].travel,
            travel("LA", "walking", 7.0, 4.0)
        );
        assert_eq!(
            updated.locations[2].travel,
            travel("LC", "walking", 0.0, 0.0)
        );
    }
}
