use serde::Serialize;
use sqlx::types::Json;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedHotspot {
    #[serde(rename = "_id")]
    pub id: String,
    pub user_id: String,
    pub hotspot_id: String,
    pub name: String,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lat: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lng: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub species: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    pub list_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub struct SavedHotspotRow {
    pub id: String,
    pub user_id: String,
    pub hotspot_id: String,
    pub name: String,
    pub lat: f64,
    pub lng: f64,
    pub species: Option<i64>,
    pub notes: Option<String>,
    pub list_ids: Json<Vec<String>>,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<SavedHotspotRow> for SavedHotspot {
    fn from(row: SavedHotspotRow) -> Self {
        Self {
            id: row.id,
            user_id: row.user_id,
            hotspot_id: row.hotspot_id,
            name: row.name,
            lat: row.lat,
            lng: row.lng,
            species: row.species,
            notes: row.notes,
            list_ids: row.list_ids.0,
            deleted_at: row.deleted_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}
