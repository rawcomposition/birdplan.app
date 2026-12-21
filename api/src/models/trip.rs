use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{Acquire, Sqlite, SqliteExecutor};
use ts_rs::TS;

use crate::error::AppResult;
use crate::models::itinerary::Day;
use crate::storage::Storage;

pub type LngLat = [f64; 2];

#[derive(Debug, Clone)]
pub struct TripRow {
    pub id: String,
    pub owner_id: String,
    pub owner_name: Option<String>,
    pub is_public: bool,
    pub name: String,
    pub region: String,
    pub custom_area: Option<Json<Vec<LngLat>>>,
    pub bounds_min_x: f64,
    pub bounds_max_x: f64,
    pub bounds_min_y: f64,
    pub bounds_max_y: f64,
    pub itinerary: Json<Vec<Day>>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub start_month: i64,
    pub end_month: i64,
    pub img_url: Option<String>,
    pub target_stars: Json<Vec<String>>,
    pub target_notes: Json<IndexMap<String, String>>,
    pub share_code: Option<String>,
    pub share_code_created_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl TripRow {
    pub fn bounds(&self) -> Bounds {
        Bounds {
            min_x: self.bounds_min_x,
            max_x: self.bounds_max_x,
            min_y: self.bounds_min_y,
            max_y: self.bounds_max_y,
        }
    }

    pub async fn find(db: impl SqliteExecutor<'_>, id: &str) -> AppResult<Option<Self>> {
        let row = sqlx::query_as!(
            TripRow,
            r#"SELECT id, owner_id, owner_name, is_public, name, region,
                custom_area AS "custom_area: Json<Vec<LngLat>>",
                bounds_min_x, bounds_max_x, bounds_min_y, bounds_max_y,
                itinerary AS "itinerary: Json<Vec<Day>>",
                start_date, end_date, start_month, end_month, img_url,
                target_stars AS "target_stars: Json<Vec<String>>",
                target_notes AS "target_notes: Json<IndexMap<String, String>>",
                share_code, share_code_created_at, created_at, updated_at
            FROM trips WHERE id = ?"#,
            id
        )
        .fetch_optional(db)
        .await?;
        Ok(row)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bounds {
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub min_x: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub max_x: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub min_y: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub max_y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HotspotFav {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "String", optional = false)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "String", optional = false)]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "String", optional = false)]
    pub range: Option<String>,
    #[serde(
        default,
        with = "crate::json::opt_num",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(as = "f64", optional = false)]
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Hotspot {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub original_name: Option<String>,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lat: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lng: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub species: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub checklists: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deleted_at: Option<String>,
    #[serde(default)]
    pub favs: Vec<HotspotFav>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CustomMarker {
    pub id: String,
    pub name: String,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lat: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lng: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "String", optional = false)]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub place_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub place_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub osm_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub osm_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Trip {
    #[serde(rename = "_id")]
    pub id: String,
    pub owner_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner_name: Option<String>,
    pub is_public: bool,
    pub name: String,
    pub region: String,
    #[serde(
        with = "crate::json::opt_points",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(as = "_", optional)]
    pub custom_area: Option<Vec<LngLat>>,
    pub bounds: Bounds,
    pub itinerary: Vec<Day>,
    pub hotspots: Vec<Hotspot>,
    pub markers: Vec<CustomMarker>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub start_month: i64,
    pub end_month: i64,
    pub img_url: Option<String>,
    pub target_stars: Vec<String>,
    pub target_notes: IndexMap<String, String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Trip {
    pub fn assemble(
        row: TripRow,
        hotspots: Vec<Hotspot>,
        markers: Vec<CustomMarker>,
        storage: &Storage,
    ) -> Self {
        let bounds = row.bounds();
        Self {
            img_url: storage.image_url(row.img_url.as_deref()),
            id: row.id,
            owner_id: row.owner_id,
            owner_name: row.owner_name,
            is_public: row.is_public,
            name: row.name,
            region: row.region,
            custom_area: row.custom_area.map(|area| area.0),
            bounds,
            itinerary: row.itinerary.0,
            hotspots,
            markers,
            start_date: row.start_date,
            end_date: row.end_date,
            start_month: row.start_month,
            end_month: row.end_month,
            target_stars: row.target_stars.0,
            target_notes: row.target_notes.0,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

struct HotspotRow {
    id: String,
    name: String,
    original_name: Option<String>,
    lat: f64,
    lng: f64,
    notes: Option<String>,
    species: Option<i64>,
    checklists: Option<i64>,
    deleted_at: Option<String>,
    favs: Json<Vec<HotspotFav>>,
}

impl From<HotspotRow> for Hotspot {
    fn from(row: HotspotRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            original_name: row.original_name,
            lat: row.lat,
            lng: row.lng,
            notes: row.notes,
            species: row.species,
            checklists: row.checklists,
            deleted_at: row.deleted_at,
            favs: row.favs.0,
        }
    }
}

pub async fn load_hotspots(db: impl SqliteExecutor<'_>, trip_id: &str) -> AppResult<Vec<Hotspot>> {
    let rows = sqlx::query_as!(
        HotspotRow,
        r#"SELECT id, name, original_name, lat, lng, notes, species, checklists, deleted_at,
            favs AS "favs: Json<Vec<HotspotFav>>"
        FROM trip_hotspots WHERE trip_id = ? ORDER BY seq"#,
        trip_id
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Hotspot::from).collect())
}

pub async fn find_hotspot(
    db: impl SqliteExecutor<'_>,
    trip_id: &str,
    hotspot_id: &str,
) -> AppResult<Option<Hotspot>> {
    let row = sqlx::query_as!(
        HotspotRow,
        r#"SELECT id, name, original_name, lat, lng, notes, species, checklists, deleted_at,
            favs AS "favs: Json<Vec<HotspotFav>>"
        FROM trip_hotspots WHERE trip_id = ? AND id = ?"#,
        trip_id,
        hotspot_id
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(Hotspot::from))
}

pub async fn load_markers(
    db: impl SqliteExecutor<'_>,
    trip_id: &str,
) -> AppResult<Vec<CustomMarker>> {
    let markers = sqlx::query_as!(
        CustomMarker,
        r#"SELECT id, name, lat, lng, notes, icon, place_id, place_type, osm_type, osm_id
        FROM trip_markers WHERE trip_id = ? ORDER BY seq"#,
        trip_id
    )
    .fetch_all(db)
    .await?;
    Ok(markers)
}

pub async fn load_trip<'a, A>(db: A, storage: &Storage, id: &str) -> AppResult<Option<Trip>>
where
    A: Acquire<'a, Database = Sqlite>,
{
    let mut conn = db.acquire().await?;
    let Some(row) = TripRow::find(&mut *conn, id).await? else {
        return Ok(None);
    };
    let hotspots = load_hotspots(&mut *conn, id).await?;
    let markers = load_markers(&mut *conn, id).await?;
    Ok(Some(Trip::assemble(row, hotspots, markers, storage)))
}

pub async fn trip_exists(db: impl SqliteExecutor<'_>, id: &str) -> AppResult<bool> {
    let found = sqlx::query_scalar!(r#"SELECT 1 AS "found!: i64" FROM trips WHERE id = ?"#, id)
        .fetch_optional(db)
        .await?;
    Ok(found.is_some())
}

pub async fn touch_trip(db: impl SqliteExecutor<'_>, trip_id: &str) -> AppResult<()> {
    let now = crate::time::now();
    sqlx::query!("UPDATE trips SET updated_at = ? WHERE id = ?", now, trip_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn save_itinerary(
    db: impl SqliteExecutor<'_>,
    trip_id: &str,
    itinerary: &[Day],
) -> AppResult<()> {
    let now = crate::time::now();
    let itinerary = Json(itinerary);
    sqlx::query!(
        "UPDATE trips SET itinerary = ?, updated_at = ? WHERE id = ?",
        itinerary,
        now,
        trip_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert_hotspot(
    db: impl SqliteExecutor<'_>,
    trip_id: &str,
    hotspot: &Hotspot,
) -> AppResult<()> {
    let favs = Json(&hotspot.favs);
    sqlx::query!(
        "INSERT INTO trip_hotspots
            (trip_id, id, name, original_name, lat, lng, notes, species, checklists, deleted_at, favs)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        trip_id,
        hotspot.id,
        hotspot.name,
        hotspot.original_name,
        hotspot.lat,
        hotspot.lng,
        hotspot.notes,
        hotspot.species,
        hotspot.checklists,
        hotspot.deleted_at,
        favs
    )
    .execute(db)
    .await?;
    Ok(())
}
