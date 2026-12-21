use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::SqlitePool;
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use super::{cast_month, region_string, validate_trip_dates};
use crate::auth::{Auth, MaybeAuth};
use crate::config::SHARE_CODE_TTL_MINUTES;
use crate::db::{immediate, is_unique_violation};
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty, parse_json, query_param};
use crate::itinerary::prune_itinerary_to_dates;
use crate::js;
use crate::kml::{HotspotTarget, trip_to_kml};
use crate::mapbox::trip_image_url;
use crate::models::itinerary::Day;
use crate::models::participant::ParticipantListMode;
use crate::models::trip::{LngLat, Trip, TripRow, load_trip};
use crate::participants::{
    TripViewer, is_editor_in_roster, is_trip_editor, load_active_roster, load_users_by_id,
    resolve_trip_lifelist,
};
use crate::state::{AppState, SharedState};
use crate::time;
use crate::utils::{
    compute_frequency, generate_open_birding_code, get_area_bounds, get_bounds, month_range,
    parse_custom_area, sanitize_file_name,
};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(get_trip).patch(update_trip).delete(delete_trip))
        .route("/privacy", patch(update_privacy))
        .route("/dates", patch(update_dates))
        .route("/export", get(export_trip))
        .route("/share-code", post(create_share_code))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripDetail {
    #[serde(flatten)]
    pub trip: Trip,
    pub is_group_trip: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub union_lifelist: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub viewer: Option<TripViewer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub viewer_lifelist: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub group_lifelist: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trip_lifelist: Option<Option<Vec<String>>>,
}

async fn get_trip(
    State(state): State<SharedState>,
    session: MaybeAuth,
    Path(trip_id): Path<String>,
) -> AppResult<Json<TripDetail>> {
    let viewer_id = session.user_id();
    let trip = load_trip(&state.db, &state.storage, &trip_id)
        .await?
        .ok_or_else(|| AppError::not_found("Trip not found"))?;
    let roster = load_active_roster(&state.db, &trip_id).await?;

    if !trip.is_public && !is_editor_in_roster(&roster, viewer_id) {
        return Err(AppError::forbidden());
    }

    let users_by_id = load_users_by_id(&state.db, &roster).await?;
    let resolved = resolve_trip_lifelist(&roster, &users_by_id, viewer_id);
    let is_group = resolved.is_group;

    let detail = match resolved.viewer {
        Some(viewer) => TripDetail {
            trip,
            is_group_trip: is_group,
            union_lifelist: resolved.union_lifelist.filter(|_| is_group),
            viewer_lifelist: resolved
                .viewer_lifelist
                .filter(|_| viewer.list_mode == ParticipantListMode::Custom),
            group_lifelist: resolved.group_lifelist.filter(|_| is_group),
            viewer: Some(viewer),
            trip_lifelist: None,
        },
        None => TripDetail {
            trip,
            is_group_trip: is_group,
            union_lifelist: resolved.union_lifelist.filter(|_| is_group),
            viewer: None,
            viewer_lifelist: None,
            group_lifelist: None,
            trip_lifelist: Some(resolved.trip_lifelist),
        },
    };

    Ok(Json(detail))
}

async fn find_editable_trip(state: &AppState, trip_id: &str, user_id: &str) -> AppResult<TripRow> {
    let trip = TripRow::find(&state.db, trip_id)
        .await?
        .ok_or_else(|| AppError::not_found("Trip not found"))?;
    if !is_trip_editor(&state.db, trip_id, Some(user_id)).await? {
        return Err(AppError::forbidden());
    }
    Ok(trip)
}

#[derive(TS)]
#[ts(export, rename_all = "camelCase")]
#[allow(dead_code)]
pub struct TripUpdateInput {
    name: String,
    region: String,
    #[ts(optional = nullable)]
    custom_area: Option<Vec<LngLat>>,
    start_date: String,
    end_date: String,
    start_month: i64,
    end_month: i64,
}

#[derive(TS)]
#[ts(export, rename_all = "camelCase")]
#[allow(dead_code)]
pub struct TripDatesInput {
    start_date: String,
    end_date: String,
}

async fn update_trip(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let trip = find_editable_trip(&state, &trip_id, &session.user_id).await?;

    let data: Map<String, Value> = js::parse_body(parse_json(&body)?)?;
    validate_trip_dates(&data)?;
    let name = match data.get("name") {
        None => None,
        Some(value) => Some(
            js::cast_string(Some(value))?
                .ok_or_else(|| AppError::bad_request("A trip name is required"))?,
        ),
    };
    let month = |key: &str| -> AppResult<Option<i64>> {
        match data.get(key) {
            None => Ok(None),
            Some(value) => cast_month(Some(value), key)?.map(Some).ok_or_else(|| {
                AppError::bad_request(format!("{key} must be a whole number from 1 to 12"))
            }),
        }
    };
    let start_month = month("startMonth")?;
    let end_month = month("endMonth")?;

    let current_area = trip.custom_area.as_ref().map(|area| area.0.clone());
    let custom_area = match data.get("customArea") {
        None => current_area.clone(),
        Some(value) => parse_custom_area(Some(value))?,
    };
    let region = data.get("region");
    let region_changed = region.and_then(Value::as_str) != Some(trip.region.as_str());
    let area_changed = custom_area != current_area;

    let mut new_image = None;
    if region_changed || area_changed {
        let region_bounds = if region_changed || custom_area.is_none() {
            Some(get_bounds(&state, region_string(region)?).await?)
        } else {
            None
        };
        let bounds = custom_area
            .as_deref()
            .map(get_area_bounds)
            .or(region_bounds)
            .ok_or_else(|| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to fetch region info",
                )
            })?;
        let img_url = state
            .storage
            .upload_mapbox_image(
                &state.http,
                &trip_image_url(&state, &bounds, custom_area.as_deref()),
            )
            .await?;
        new_image = Some((bounds, img_url));
    }

    let region = region_string(region)?;
    let start_date = data
        .get("startDate")
        .map(|value| js::cast_string(Some(value)))
        .transpose()?
        .flatten();
    let end_date = data
        .get("endDate")
        .map(|value| js::cast_string(Some(value)))
        .transpose()?
        .flatten();
    let prune_start = js::primitive_to_string(data.get("startDate"));
    let prune_end = js::primitive_to_string(data.get("endDate"));
    let custom_area = custom_area.map(SqlJson);
    let now = time::now();

    let mut tx = immediate(&state.db).await?;
    let itinerary = sqlx::query_scalar!(
        r#"SELECT itinerary AS "itinerary: SqlJson<Vec<Day>>" FROM trips WHERE id = ?"#,
        trip_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .map(|itinerary| itinerary.0)
    .unwrap_or_default();
    let pruned = prune_itinerary_to_dates(&itinerary, prune_start.as_deref(), prune_end.as_deref());
    let pruned = (pruned.len() != itinerary.len()).then_some(SqlJson(pruned));

    sqlx::query!(
        "UPDATE trips SET
            name = COALESCE(?, name), region = ?, start_date = ?, end_date = ?,
            start_month = COALESCE(?, start_month), end_month = COALESCE(?, end_month),
            itinerary = COALESCE(?, itinerary), custom_area = ?, updated_at = ?
        WHERE id = ?",
        name,
        region,
        start_date,
        end_date,
        start_month,
        end_month,
        pruned,
        custom_area,
        now,
        trip_id
    )
    .execute(&mut *tx)
    .await?;
    if let Some((bounds, img_url)) = new_image {
        sqlx::query!(
            "UPDATE trips SET bounds_min_x = ?, bounds_max_x = ?, bounds_min_y = ?, bounds_max_y = ?,
                img_url = ?
            WHERE id = ?",
            bounds.min_x,
            bounds.max_x,
            bounds.min_y,
            bounds.max_y,
            img_url,
            trip_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(empty())
}

async fn update_privacy(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let is_public = js::parse_body::<Map<String, Value>>(body)?
        .get("isPublic")
        .and_then(Value::as_bool)
        .ok_or_else(|| AppError::bad_request("isPublic must be a boolean"))?;

    find_editable_trip(&state, &trip_id, &session.user_id).await?;

    let now = time::now();
    sqlx::query!(
        "UPDATE trips SET is_public = ?, updated_at = ? WHERE id = ?",
        is_public,
        now,
        trip_id
    )
    .execute(&state.db)
    .await?;

    Ok(empty())
}

fn as_iso_date(value: Option<&Value>) -> Option<&str> {
    let value = value?.as_str()?;
    let bytes = value.as_bytes();
    let valid = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
        && chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok();
    valid.then_some(value)
}

async fn update_dates(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    let data: Map<String, Value> = js::parse_body(body)?;
    let (Some(start_date), Some(end_date)) = (
        as_iso_date(data.get("startDate")),
        as_iso_date(data.get("endDate")),
    ) else {
        return Err(AppError::bad_request(
            "startDate and endDate must be YYYY-MM-DD dates",
        ));
    };
    if end_date < start_date {
        return Err(AppError::bad_request(
            "endDate must be on or after startDate",
        ));
    }

    find_editable_trip(&state, &trip_id, &session.user_id).await?;

    let start_month: i64 = start_date[5..7].parse().unwrap_or_default();
    let end_month: i64 = end_date[5..7].parse().unwrap_or_default();
    let now = time::now();

    let mut tx = immediate(&state.db).await?;
    let itinerary = sqlx::query_scalar!(
        r#"SELECT itinerary AS "itinerary: SqlJson<Vec<Day>>" FROM trips WHERE id = ?"#,
        trip_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .map(|itinerary| itinerary.0)
    .unwrap_or_default();
    let pruned = prune_itinerary_to_dates(&itinerary, Some(start_date), Some(end_date));
    let pruned = (pruned.len() != itinerary.len()).then_some(SqlJson(pruned));
    sqlx::query!(
        "UPDATE trips SET start_date = ?, end_date = ?, start_month = ?, end_month = ?,
            itinerary = COALESCE(?, itinerary), updated_at = ?
        WHERE id = ?",
        start_date,
        end_date,
        start_month,
        end_month,
        pruned,
        now,
        trip_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(empty())
}

async fn delete_trip(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
) -> AppResult<Json<Value>> {
    let trip = TripRow::find(&state.db, &trip_id)
        .await?
        .ok_or_else(|| AppError::not_found("Trip not found"))?;
    if trip.owner_id != session.user_id {
        return Err(AppError::forbidden());
    }

    sqlx::query!("DELETE FROM trips WHERE id = ?", trip_id)
        .execute(&state.db)
        .await?;

    Ok(empty())
}

#[derive(Deserialize)]
struct LocationTargets {
    items: Vec<LocationTarget>,
    samples: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct LocationTarget {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    code: Option<String>,
    obs: Vec<Option<f64>>,
}

fn nan_for_missing(values: &[Option<f64>]) -> Vec<f64> {
    values.iter().map(|v| v.unwrap_or(f64::NAN)).collect()
}

async fn fetch_location_targets(state: &AppState, base: &str, hotspot_id: &str) -> Option<Value> {
    let response = state
        .http
        .get(format!("{base}/api/v1/targets/location/{hotspot_id}"))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.json::<Value>().await.ok()
}

async fn export_trip(
    State(state): State<SharedState>,
    session: MaybeAuth,
    Path(trip_id): Path<String>,
    RawQuery(query): RawQuery,
) -> AppResult<Response> {
    let user_id = session.user_id();
    let targets = query_param(query.as_deref(), "targets");

    let trip = load_trip(&state.db, &state.storage, &trip_id).await?;
    let roster = load_active_roster(&state.db, &trip_id).await?;
    let trip = trip.ok_or_else(|| AppError::not_found("Trip not found"))?;
    if !trip.is_public && !is_editor_in_roster(&roster, user_id) {
        return Err(AppError::forbidden());
    }

    let users_by_id = load_users_by_id(&state.db, &roster).await?;
    let resolved = resolve_trip_lifelist(&roster, &users_by_id, user_id);
    let personal = resolved
        .viewer_lifelist
        .clone()
        .filter(|_| targets.as_deref() == Some("personal"));
    let mut lifelist = personal
        .or(resolved.group_lifelist)
        .or(resolved.trip_lifelist)
        .or(resolved.viewer_lifelist);
    if lifelist.is_none()
        && let Some(user_id) = user_id
    {
        lifelist = sqlx::query_scalar!(
            r#"SELECT lifelist AS "lifelist: SqlJson<Vec<String>>" FROM users WHERE id = ?"#,
            user_id
        )
        .fetch_optional(&state.db)
        .await?
        .map(|list| list.0);
    }
    let lifelist = lifelist.unwrap_or_default();
    let months = month_range(trip.start_month, trip.end_month);

    let mut hotspot_targets: HashMap<String, Vec<HotspotTarget>> = HashMap::new();
    if let Some(base) = state.config.openbirding_api_url.as_deref()
        && !trip.hotspots.is_empty()
    {
        let results = futures::future::join_all(
            trip.hotspots
                .iter()
                .map(|hotspot| fetch_location_targets(&state, base, &hotspot.id)),
        )
        .await;
        if results.iter().all(Option::is_none) {
            return Err(AppError::new(
                StatusCode::BAD_GATEWAY,
                "Failed to fetch target data from OpenBirding",
            ));
        }

        for (hotspot, data) in trip.hotspots.iter().zip(results) {
            let Some(data) = data else { continue };
            let data: LocationTargets = serde_json::from_value(data)?;
            let samples = nan_for_missing(&data.samples);
            let mut items: Vec<HotspotTarget> = data
                .items
                .into_iter()
                .map(|item| HotspotTarget {
                    frequency: compute_frequency(&nan_for_missing(&item.obs), &samples, &months),
                    name: item.name.unwrap_or_else(|| "undefined".into()),
                    code: item.code,
                })
                .filter(|it| {
                    !it.code.as_ref().is_some_and(|code| lifelist.contains(code))
                        && it.frequency >= 5.0
                })
                .collect();
            items.sort_by(|a, b| b.frequency.total_cmp(&a.frequency));
            hotspot_targets.insert(hotspot.id.clone(), items);
        }
    }

    let kml = trip_to_kml(&trip, &hotspot_targets);
    let disposition = format!(
        "attachment; filename=\"{}.kml\"",
        sanitize_file_name(&trip.name)
    );
    Ok((
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                "application/vnd.google-earth.kml+xml".to_string(),
            ),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        kml,
    )
        .into_response())
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripShareCode {
    pub share_code: String,
    pub expires_at: String,
}

const SHARE_CODE_MAX_RETRIES: usize = 5;

fn share_code_expiry(created_at: &str) -> AppResult<String> {
    let created_ms =
        time::to_ms(created_at).ok_or_else(|| AppError::internal("Invalid time value"))?;
    Ok(time::from_ms(
        created_ms + SHARE_CODE_TTL_MINUTES * 60 * 1000,
    ))
}

async fn create_share_code(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
) -> AppResult<Json<TripShareCode>> {
    let existing = find_editable_trip(&state, &trip_id, &session.user_id).await?;

    let ttl_ms = SHARE_CODE_TTL_MINUTES * 60 * 1000;
    if let (Some(code), Some(created_at)) = (
        existing.share_code.filter(|code| !code.is_empty()),
        existing.share_code_created_at,
    ) {
        let still_valid = time::to_ms(&created_at).is_none_or(|ms| time::now_ms() - ms <= ttl_ms);
        if still_valid {
            return Ok(Json(TripShareCode {
                share_code: code,
                expires_at: share_code_expiry(&created_at)?,
            }));
        }
    }

    let saved = assign_share_code(&state.db, &trip_id, generate_open_birding_code).await?;
    Ok(Json(saved))
}

async fn assign_share_code(
    db: &SqlitePool,
    trip_id: &str,
    mut next_code: impl FnMut() -> String,
) -> AppResult<TripShareCode> {
    for attempt in 0..SHARE_CODE_MAX_RETRIES {
        let code = next_code();
        let now = time::now();
        let updated = sqlx::query!(
            r#"UPDATE trips SET share_code = ?, share_code_created_at = ?, updated_at = ?
            WHERE id = ?
            RETURNING share_code AS "share_code!", share_code_created_at AS "share_code_created_at!""#,
            code,
            now,
            now,
            trip_id
        )
        .fetch_optional(db)
        .await;
        match updated {
            Ok(Some(row)) => {
                return Ok(TripShareCode {
                    expires_at: share_code_expiry(&row.share_code_created_at)?,
                    share_code: row.share_code,
                });
            }
            Ok(None) => {
                return Err(AppError::internal(
                    "Trip disappeared while saving share code",
                ));
            }
            Err(err) if is_unique_violation(&err) && attempt + 1 < SHARE_CODE_MAX_RETRIES => {}
            Err(err) => return Err(err.into()),
        }
    }

    Err(AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Failed to generate share code",
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso_dates_must_be_real_dates() {
        use serde_json::json;

        use super::as_iso_date;

        assert_eq!(as_iso_date(Some(&json!("2026-02-28"))), Some("2026-02-28"));
        for invalid in [
            "2026-13-01",
            "2026-00-10",
            "2026-02-30",
            "2026-2-3",
            "20260203",
        ] {
            assert_eq!(as_iso_date(Some(&json!(invalid))), None, "{invalid}");
        }
        assert_eq!(as_iso_date(Some(&json!(20260203))), None);
        assert_eq!(as_iso_date(None), None);
    }

    use super::*;

    async fn insert_trip(db: &SqlitePool, id: &str, share_code: Option<&str>) {
        let now = time::now();
        sqlx::query!(
            "INSERT INTO trips (id, owner_id, name, region, bounds_min_x, bounds_max_x,
                bounds_min_y, bounds_max_y, start_month, end_month, share_code, created_at, updated_at)
            VALUES (?, 'owner', 'Trip', 'US', 0, 0, 0, 0, 1, 1, ?, ?, ?)",
            id,
            share_code,
            now,
            now
        )
        .execute(db)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn share_code_retries_on_collision() {
        let db = crate::db::test_pool().await;
        insert_trip(&db, "taken", Some("111111")).await;
        insert_trip(&db, "trip", None).await;

        let mut codes = ["111111", "222222"].into_iter().map(String::from);
        let saved = assign_share_code(&db, "trip", || codes.next().unwrap())
            .await
            .unwrap();
        assert_eq!(saved.share_code, "222222");

        let always_taken = assign_share_code(&db, "trip", || "111111".to_string()).await;
        assert!(always_taken.is_err());
    }
}
