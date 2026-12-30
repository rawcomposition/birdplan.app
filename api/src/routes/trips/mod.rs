mod hotspots;
mod itinerary;
mod markers;
mod participants;
mod targets;
mod trip;

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::Engine;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE_NO_PAD};
use chrono::{Duration, NaiveDate};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::config::SHARE_CODE_TTL_MINUTES;
use crate::db;
use crate::error::{AppError, AppResult};
use crate::hotspot_import::{build_imported_hotspots, list_hotspot_ids};
use crate::http::{JsonBody, client_ip, query_param};
use crate::ids::{nano_id, nano_id_with_length};
use crate::js;
use crate::mapbox::trip_image_url;
use crate::models::trip::{
    Bounds, CustomMarker, Hotspot, HotspotFav, LngLat, TripRow, insert_hotspot, load_hotspots,
    load_markers,
};
use crate::state::{AppState, SharedState};
use crate::time;
use crate::users::gravatar_hash;
use crate::utils::{get_area_bounds, get_bounds, parse_custom_area};

pub fn router() -> Router<SharedState> {
    let trip = trip::router()
        .nest("/targets", targets::router())
        .nest("/markers", markers::router())
        .nest("/hotspots", hotspots::router())
        .nest("/itinerary", itinerary::router())
        .nest("/participants", participants::router());
    routes().nest("/{trip_id}", trip)
}

fn routes() -> Router<SharedState> {
    Router::new()
        .route("/", get(list_trips).post(create_trip))
        .route("/stats", get(trip_stats))
        .route("/openbirding/{code_or_token}", get(openbirding_import))
}

const SHARE_CODE_LIMIT: i64 = 10;
const SHARE_CODE_WINDOW_MS: i64 = 15 * 60 * 1000;
const SHARE_CODE_LIMIT_MESSAGE: &str = "Too many attempts, please try again later";
const DEFAULT_PAGE_SIZE: f64 = 12.0;
const MAX_PAGE_SIZE: f64 = 50.0;

struct LimiterClient {
    hits: i64,
    reset_at_ms: i64,
}

static SHARE_CODE_LIMITER: LazyLock<Mutex<HashMap<String, LimiterClient>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn hit_share_code_limiter(key: &str) -> (i64, i64) {
    let now = time::now_ms();
    let mut clients = SHARE_CODE_LIMITER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    clients.retain(|_, client| client.reset_at_ms > now);
    let client = clients
        .entry(key.to_string())
        .or_insert_with(|| LimiterClient {
            hits: 0,
            reset_at_ms: now + SHARE_CODE_WINDOW_MS,
        });
    client.hits += 1;
    (client.hits, client.reset_at_ms)
}

fn set_header(response: &mut Response, name: &'static str, value: String) {
    if let Ok(value) = HeaderValue::from_str(&value) {
        response.headers_mut().insert(name, value);
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenBirdingImportHotspot {
    pub id: String,
    pub name: String,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lat: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lng: f64,
    pub species: i64,
    pub notes: Option<String>,
    pub favs: Vec<HotspotFav>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenBirdingImportMarker {
    pub id: String,
    pub name: String,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lat: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lng: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenBirdingTripImport {
    pub id: String,
    pub name: String,
    pub start_month: i64,
    pub end_month: i64,
    pub bounds: Bounds,
    pub hotspots: Vec<OpenBirdingImportHotspot>,
    pub markers: Vec<OpenBirdingImportMarker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub update_token: Option<String>,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

fn serialize_trip_for_import(
    row: &TripRow,
    hotspots: Vec<Hotspot>,
    markers: Vec<CustomMarker>,
) -> OpenBirdingTripImport {
    OpenBirdingTripImport {
        id: row.id.clone(),
        name: row.name.clone(),
        start_month: row.start_month,
        end_month: row.end_month,
        bounds: row.bounds(),
        hotspots: hotspots
            .into_iter()
            .map(|h| OpenBirdingImportHotspot {
                id: h.id,
                name: h.name,
                lat: h.lat,
                lng: h.lng,
                species: h.species.unwrap_or(0),
                notes: non_empty(h.notes),
                favs: h.favs,
            })
            .collect(),
        markers: markers
            .into_iter()
            .map(|m| OpenBirdingImportMarker {
                id: m.id,
                name: m.name,
                lat: m.lat,
                lng: m.lng,
                icon: m.icon,
                notes: non_empty(m.notes),
            })
            .collect(),
        update_token: None,
    }
}

fn is_share_code(value: &str) -> bool {
    value.len() == 6 && value.bytes().all(|b| b.is_ascii_digit())
}

async fn openbirding_import(
    State(state): State<SharedState>,
    Path(code_or_token): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (hits, reset_at_ms) = hit_share_code_limiter(&client_ip(&headers));
    let limited = hits > SHARE_CODE_LIMIT;
    let mut response = if limited {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "message": SHARE_CODE_LIMIT_MESSAGE })),
        )
            .into_response()
    } else {
        import_trip(&state, &code_or_token).await.into_response()
    };

    let reset_seconds = ((reset_at_ms - time::now_ms()) as f64 / 1000.0)
        .ceil()
        .max(0.0) as i64;
    set_header(
        &mut response,
        "ratelimit-policy",
        format!("{SHARE_CODE_LIMIT};w={}", SHARE_CODE_WINDOW_MS / 1000),
    );
    set_header(
        &mut response,
        "ratelimit-limit",
        SHARE_CODE_LIMIT.to_string(),
    );
    set_header(
        &mut response,
        "ratelimit-remaining",
        (SHARE_CODE_LIMIT - hits).max(0).to_string(),
    );
    if reset_seconds != 0 {
        set_header(&mut response, "ratelimit-reset", reset_seconds.to_string());
    }
    if limited {
        set_header(&mut response, "retry-after", reset_seconds.to_string());
    }
    response
}

async fn import_trip(
    state: &AppState,
    code_or_token: &str,
) -> AppResult<Json<OpenBirdingTripImport>> {
    if code_or_token.is_empty() {
        return Err(AppError::bad_request("Code or token is required"));
    }

    if is_share_code(code_or_token) {
        let min_created_at = time::from_now(-Duration::minutes(SHARE_CODE_TTL_MINUTES));
        let now = time::now();
        let mut tx = db::immediate(&state.db).await?;
        let claimed = sqlx::query_scalar!(
            r#"UPDATE trips SET share_code = NULL, share_code_created_at = NULL, updated_at = ?
            WHERE share_code = ? AND share_code_created_at >= ?
            RETURNING id AS "id!""#,
            now,
            code_or_token,
            min_created_at
        )
        .fetch_optional(&mut *tx)
        .await?;

        let Some(trip_id) = claimed else {
            tx.rollback().await?;
            let expired = sqlx::query_scalar!(
                r#"SELECT 1 AS "found!: i64" FROM trips WHERE share_code = ?"#,
                code_or_token
            )
            .fetch_optional(&state.db)
            .await?;
            if expired.is_some() {
                return Err(AppError::new(StatusCode::GONE, "Code has expired"));
            }
            return Err(AppError::not_found("Trip not found"));
        };

        let trip = TripRow::find(&mut *tx, &trip_id)
            .await?
            .ok_or_else(|| AppError::not_found("Trip not found"))?;
        let hotspots = load_hotspots(&mut *tx, &trip_id).await?;
        let markers = load_markers(&mut *tx, &trip_id).await?;
        let token_id = nano_id_with_length(32);
        sqlx::query!(
            "INSERT INTO integration_tokens (id, trip_id, type, last_used_at, created_at, updated_at)
            VALUES (?, ?, 'openbirding', NULL, ?, ?)",
            token_id,
            trip_id,
            now,
            now
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut import = serialize_trip_for_import(&trip, hotspots, markers);
        import.update_token = Some(token_id);
        return Ok(Json(import));
    }

    let now = time::now();
    let trip_id = sqlx::query_scalar!(
        "UPDATE integration_tokens SET last_used_at = ?, updated_at = ?
        WHERE id = ? AND type = 'openbirding'
        RETURNING trip_id",
        now,
        now,
        code_or_token
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("Invalid token"))?;

    let mut conn = state.db.acquire().await?;
    let trip = TripRow::find(&mut *conn, &trip_id)
        .await?
        .ok_or_else(|| AppError::not_found("Trip not found"))?;
    let hotspots = load_hotspots(&mut *conn, &trip_id).await?;
    let markers = load_markers(&mut *conn, &trip_id).await?;
    Ok(Json(serialize_trip_for_import(&trip, hotspots, markers)))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripStats {
    pub trip_count: i64,
    pub hotspot_total: i64,
    pub country_count: i64,
}

async fn trip_stats(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<TripStats>> {
    let rows = sqlx::query!(
        r#"SELECT t.region,
            (SELECT COUNT(*) FROM trip_hotspots h WHERE h.trip_id = t.id) AS "hotspot_count!: i64"
        FROM trips t
        WHERE t.id IN (SELECT trip_id FROM participants WHERE user_id = ? AND status = 'active')"#,
        session.user_id
    )
    .fetch_all(&state.db)
    .await?;

    let mut countries = HashSet::new();
    for row in &rows {
        for code in row.region.split(',') {
            let country = code.split('-').next().unwrap_or_default();
            if !country.is_empty() {
                countries.insert(country.to_string());
            }
        }
    }

    Ok(Json(TripStats {
        trip_count: rows.len() as i64,
        hotspot_total: rows.iter().map(|row| row.hotspot_count).sum(),
        country_count: countries.len() as i64,
    }))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripListParticipant {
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
    pub gravatar_hash: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripListItem {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub region: String,
    pub img_url: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub start_month: i64,
    pub end_month: i64,
    pub hotspot_count: i64,
    pub participants: Vec<TripListParticipant>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripListPage {
    pub trips: Vec<TripListItem>,
    pub next_cursor: Option<String>,
}

struct Cursor {
    created_at: String,
    id: String,
}

fn page_limit(raw: Option<&str>) -> AppResult<i64> {
    let requested = raw.map_or(f64::NAN, js::string_to_number);
    let requested = if requested == 0.0 || requested.is_nan() {
        DEFAULT_PAGE_SIZE
    } else {
        requested
    };
    let limit = requested.clamp(1.0, MAX_PAGE_SIZE);
    if limit.fract() != 0.0 {
        return Err(AppError::internal(format!(
            "invalid argument to $limit stage: Expected an integer: $limit: {}",
            limit + 1.0
        )));
    }
    Ok(limit as i64)
}

fn decode_base64url_lenient(input: &str) -> Vec<u8> {
    let mut cleaned: String = input
        .chars()
        .take_while(|c| *c != '=')
        .filter_map(|c| match c {
            '+' | '-' => Some('-'),
            '/' | '_' => Some('_'),
            c if c.is_ascii_alphanumeric() => Some(c),
            _ => None,
        })
        .collect();
    if cleaned.len() % 4 == 1 {
        cleaned.pop();
    }
    LENIENT_BASE64URL.decode(cleaned).unwrap_or_default()
}

const LENIENT_BASE64URL: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::URL_SAFE,
    GeneralPurposeConfig::new()
        .with_encode_padding(false)
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

fn decode_cursor(raw: &str) -> Option<Cursor> {
    let bytes = decode_base64url_lenient(raw);
    let parsed: Value = serde_json::from_str(&String::from_utf8_lossy(&bytes)).ok()?;
    let created_at = parsed.get("c")?.as_str()?;
    let id = parsed.get("i")?.as_str()?;
    Some(Cursor {
        created_at: created_at.to_string(),
        id: id.to_string(),
    })
}

fn cursor_date(value: &str) -> String {
    time::parse(value)
        .or_else(|| {
            NaiveDate::parse_from_str(value, "%Y-%m-%d")
                .ok()
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .map(|at| at.and_utc())
        })
        .map(time::format)
        .unwrap_or_else(|| time::from_ms(0))
}

fn encode_cursor(created_at: &str, id: &str) -> String {
    let created_at = time::parse(created_at).map_or_else(|| created_at.to_string(), time::format);
    let payload = json!({ "c": created_at, "i": id }).to_string();
    URL_SAFE_NO_PAD.encode(payload)
}

async fn list_trips(
    State(state): State<SharedState>,
    Auth(session): Auth,
    RawQuery(query): RawQuery,
) -> AppResult<Json<TripListPage>> {
    let limit = page_limit(query_param(query.as_deref(), "limit").as_deref())?;
    let cursor = query_param(query.as_deref(), "cursor")
        .filter(|c| !c.is_empty())
        .and_then(|c| decode_cursor(&c));
    let cursor_at = cursor.as_ref().map(|c| cursor_date(&c.created_at));
    let cursor_id = cursor.map(|c| c.id);
    let fetch = limit + 1;

    let mut rows = sqlx::query!(
        r#"SELECT t.id, t.name, t.region, t.img_url, t.start_date, t.end_date,
            t.start_month, t.end_month, t.created_at,
            (SELECT COUNT(*) FROM trip_hotspots h WHERE h.trip_id = t.id) AS "hotspot_count!: i64"
        FROM trips t
        WHERE t.id IN (SELECT trip_id FROM participants WHERE user_id = ?1 AND status = 'active')
            AND (?2 IS NULL OR t.created_at < ?2 OR (t.created_at = ?2 AND t.id < ?3))
        ORDER BY t.created_at DESC, t.id DESC
        LIMIT ?4"#,
        session.user_id,
        cursor_at,
        cursor_id,
        fetch
    )
    .fetch_all(&state.db)
    .await?;

    let has_more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let next_cursor = rows
        .last()
        .filter(|_| has_more)
        .map(|last| encode_cursor(&last.created_at, &last.id));

    let page_ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    let page_ids = db::json_list(&page_ids);
    let roster = sqlx::query!(
        r#"SELECT p.id, p.trip_id, p.user_id, p.name, u.photo_url AS "photo_url?",
            u.email AS "email?"
        FROM participants p
        LEFT JOIN users u ON u.id = p.user_id
        WHERE p.trip_id IN (SELECT value FROM json_each(?)) AND p.status = 'active'
        ORDER BY p.created_at, p.rowid"#,
        page_ids
    )
    .fetch_all(&state.db)
    .await?;

    let mut participants_by_trip: HashMap<String, Vec<TripListParticipant>> = HashMap::new();
    for p in roster {
        let has_user = p.user_id.as_deref().is_some_and(|id| !id.is_empty());
        let gravatar_hash = p
            .email
            .filter(|_| has_user)
            .and_then(|email| gravatar_hash(&email));
        participants_by_trip
            .entry(p.trip_id)
            .or_default()
            .push(TripListParticipant {
                id: p.id,
                photo_url: p.photo_url.filter(|_| has_user),
                gravatar_hash,
                user_id: p.user_id,
                name: p.name,
            });
    }

    let trips = rows
        .into_iter()
        .map(|row| TripListItem {
            participants: participants_by_trip.remove(&row.id).unwrap_or_default(),
            img_url: state.storage.image_url(row.img_url.as_deref()),
            id: row.id,
            name: row.name,
            region: row.region,
            start_date: row.start_date,
            end_date: row.end_date,
            start_month: row.start_month,
            end_month: row.end_month,
            hotspot_count: row.hotspot_count,
        })
        .collect();

    Ok(Json(TripListPage { trips, next_cursor }))
}

fn js_less_than(a: &Value, b: &Value) -> bool {
    let primitive = |value: &Value| match value {
        Value::Array(_) | Value::Object(_) => Value::String(js::to_string(Some(value))),
        other => other.clone(),
    };
    match (primitive(a), primitive(b)) {
        (Value::String(a), Value::String(b)) => a.encode_utf16().lt(b.encode_utf16()),
        (a, b) => js::to_number(Some(&a)) < js::to_number(Some(&b)),
    }
}

fn validate_trip_dates(data: &Map<String, Value>) -> AppResult<()> {
    let start_date = data.get("startDate");
    let end_date = data.get("endDate");
    if !js::truthy(start_date) {
        return Err(AppError::bad_request("A start date is required"));
    }
    if !js::truthy(end_date) {
        return Err(AppError::bad_request("An end date is required"));
    }
    if let (Some(start_date), Some(end_date)) = (start_date, end_date)
        && js_less_than(end_date, start_date)
    {
        return Err(AppError::bad_request(
            "End date must be on or after the start date",
        ));
    }
    Ok(())
}

fn required_error(path: &str) -> AppError {
    AppError::internal(format!("Trip validation failed: {path} is required"))
}

fn cast_month(value: Option<&Value>, path: &str) -> AppResult<Option<i64>> {
    match js::cast_number(value)? {
        None => Ok(None),
        Some(n) if n.fract() == 0.0 && (1.0..=12.0).contains(&n) => Ok(Some(n as i64)),
        Some(_) => Err(AppError::bad_request(format!(
            "{path} must be a whole number from 1 to 12"
        ))),
    }
}

struct NewTripFields {
    name: String,
    region: String,
    start_date: Option<String>,
    end_date: Option<String>,
    start_month: i64,
    end_month: i64,
}

impl NewTripFields {
    fn cast(data: &Map<String, Value>) -> AppResult<Self> {
        let required_string = |key: &str| {
            js::cast_string(data.get(key))?
                .filter(|v| !v.is_empty())
                .ok_or_else(|| required_error(key))
        };
        let required_month =
            |key: &str| cast_month(data.get(key), key)?.ok_or_else(|| required_error(key));
        Ok(Self {
            name: required_string("name")?,
            region: required_string("region")?,
            start_date: js::cast_string(data.get("startDate"))?,
            end_date: js::cast_string(data.get("endDate"))?,
            start_month: required_month("startMonth")?,
            end_month: required_month("endMonth")?,
        })
    }
}

fn region_string(value: Option<&Value>) -> AppResult<&str> {
    value
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::internal("regionString.split is not a function"))
}

#[derive(TS)]
#[ts(export, rename_all = "camelCase")]
#[allow(dead_code)]
pub struct TripInput {
    name: String,
    region: String,
    #[ts(optional = nullable)]
    custom_area: Option<Vec<LngLat>>,
    start_date: String,
    end_date: String,
    start_month: i64,
    end_month: i64,
    #[ts(optional)]
    list_id: Option<String>,
    #[ts(optional)]
    include_notes: Option<bool>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CreatedTrip {
    pub id: String,
}

async fn create_trip(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<CreatedTrip>> {
    let mut data: Map<String, Value> = js::parse_body(body)?;
    let list_id = data.remove("listId");
    let include_notes = data
        .remove("includeNotes")
        .is_none_or(|value| js::truthy(Some(&value)));
    let raw_custom_area = data.remove("customArea");
    validate_trip_dates(&data)?;
    let custom_area = parse_custom_area(raw_custom_area.as_ref())?;
    for key in ["startMonth", "endMonth"] {
        cast_month(data.get(key), key)?;
    }

    let region_bounds = get_bounds(&state, region_string(data.get("region"))?).await?;
    let bounds = custom_area
        .as_deref()
        .map_or(region_bounds, get_area_bounds);
    let img_url = state
        .storage
        .upload_mapbox_image(
            &state.http,
            &trip_image_url(&state, &bounds, custom_area.as_deref()),
        )
        .await?;

    let owner_name = sqlx::query_scalar!("SELECT name FROM users WHERE id = ?", session.user_id)
        .fetch_optional(&state.db)
        .await?
        .flatten()
        .unwrap_or_default();

    let hotspots = match list_id.filter(|value| js::truthy(Some(value))) {
        Some(list_id) => {
            let list_id = js::cast_string(Some(&list_id))?.unwrap_or_default();
            let hotspot_ids = list_hotspot_ids(&state.db, &session.user_id, &list_id).await?;
            build_imported_hotspots(&state, &session.user_id, &hotspot_ids, &[], include_notes)
                .await?
        }
        None => Vec::new(),
    };

    let fields = NewTripFields::cast(&data)?;
    let id = nano_id();
    let custom_area = custom_area.map(SqlJson);
    let now = time::now();

    let mut tx = db::immediate(&state.db).await?;
    sqlx::query!(
        "INSERT INTO trips
            (id, owner_id, is_public, name, region, custom_area,
            bounds_min_x, bounds_max_x, bounds_min_y, bounds_max_y, itinerary,
            start_date, end_date, start_month, end_month, img_url, target_stars, target_notes,
            share_code, share_code_created_at, created_at, updated_at)
        VALUES (?, ?, 0, ?, ?, ?, ?, ?, ?, ?, '[]', ?, ?, ?, ?, ?, '[]', '{}', NULL, NULL, ?, ?)",
        id,
        session.user_id,
        fields.name,
        fields.region,
        custom_area,
        bounds.min_x,
        bounds.max_x,
        bounds.min_y,
        bounds.max_y,
        fields.start_date,
        fields.end_date,
        fields.start_month,
        fields.end_month,
        img_url,
        now,
        now
    )
    .execute(&mut *tx)
    .await?;
    for hotspot in &hotspots {
        insert_hotspot(&mut *tx, &id, hotspot).await?;
    }
    let participant_id = nano_id();
    sqlx::query!(
        "INSERT INTO participants
            (id, trip_id, status, user_id, name, list_mode, lifelist, is_owner, created_at, updated_at)
        VALUES (?, ?, 'active', ?, ?, 'world', '[]', 1, ?, ?)",
        participant_id,
        id,
        session.user_id,
        owner_name,
        now,
        now
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(CreatedTrip { id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_limit_matches_node_clamping() {
        assert_eq!(page_limit(None).unwrap(), 12);
        assert_eq!(page_limit(Some("0")).unwrap(), 12);
        assert_eq!(page_limit(Some("abc")).unwrap(), 12);
        assert_eq!(page_limit(Some("-5")).unwrap(), 1);
        assert_eq!(page_limit(Some("500")).unwrap(), 50);
        assert!(page_limit(Some("3.5")).is_err());
    }

    #[test]
    fn cursor_round_trips_and_decodes_leniently() {
        let encoded = encode_cursor("2024-01-01T00:00:00.000Z", "abc");
        assert_eq!(
            encoded,
            "eyJjIjoiMjAyNC0wMS0wMVQwMDowMDowMC4wMDBaIiwiaSI6ImFiYyJ9"
        );
        let decoded = decode_cursor(&format!(" {}!!=junk", encoded)).unwrap();
        assert_eq!(decoded.created_at, "2024-01-01T00:00:00.000Z");
        assert_eq!(decoded.id, "abc");
        assert!(decode_cursor("not a cursor").is_none());
        assert!(decode_cursor(&URL_SAFE_NO_PAD.encode(r#"["a","b"]"#)).is_none());
        assert_eq!(cursor_date("garbage"), "1970-01-01T00:00:00.000Z");
        assert_eq!(cursor_date("2026-01-01"), "2026-01-01T00:00:00.000Z");
    }

    #[test]
    fn trip_dates_follow_js_truthiness() {
        let data = |v: Value| v.as_object().unwrap().clone();
        assert!(validate_trip_dates(&data(json!({}))).is_err());
        assert!(validate_trip_dates(&data(json!({ "startDate": "", "endDate": "x" }))).is_err());
        assert!(
            validate_trip_dates(&data(
                json!({ "startDate": "2026-02-01", "endDate": "2026-01-31" })
            ))
            .is_err()
        );
        assert!(
            validate_trip_dates(&data(
                json!({ "startDate": "2026-01-01", "endDate": "2026-01-01" })
            ))
            .is_ok()
        );
    }

    #[test]
    fn date_comparison_follows_js_relational_rules() {
        assert!(js_less_than(&json!("2026-01-31"), &json!("2026-02-01")));
        assert!(js_less_than(&json!(["2026-01-31"]), &json!("2026-02-01")));
        assert!(js_less_than(&json!(1), &json!("2")));
        assert!(!js_less_than(&json!("10"), &json!(9)));
    }

    #[test]
    fn months_must_be_whole_numbers() {
        let month = |v: Value| cast_month(Some(&v), "p");
        assert_eq!(month(json!("7")).unwrap(), Some(7));
        assert_eq!(month(json!(true)).unwrap(), Some(1));
        assert_eq!(month(json!(12)).unwrap(), Some(12));
        assert_eq!(month(json!("")).unwrap(), None);
        assert_eq!(month(json!(null)).unwrap(), None);
        assert_eq!(cast_month(None, "p").unwrap(), None);
        assert!(month(json!("x")).is_err());
        let bad_request = |v: Value| month(v).unwrap_err().to_string();
        for value in [json!(1.5), json!(0), json!(13), json!(-1), json!(false)] {
            assert_eq!(
                bad_request(value),
                "400 Bad Request: p must be a whole number from 1 to 12"
            );
        }
    }

    #[test]
    fn new_trips_only_take_trip_input_fields() {
        let data = json!({
            "name": "Trip", "region": "US", "startDate": "2026-01-01", "endDate": "2026-01-02",
            "startMonth": "1", "endMonth": 1, "_id": "x", "isPublic": false, "shareCode": "123456"
        });
        let fields = NewTripFields::cast(data.as_object().unwrap()).unwrap();
        assert_eq!(fields.name, "Trip");
        assert_eq!(fields.start_month, 1);
        assert!(NewTripFields::cast(json!({ "name": "Trip" }).as_object().unwrap()).is_err());
    }
}
