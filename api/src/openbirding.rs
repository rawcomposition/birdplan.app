use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenBirdingHotspot {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub subnational1_code: Option<String>,
    #[serde(default)]
    pub subnational2_code: Option<String>,
    #[serde(default)]
    pub region_code: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub region_name: Option<String>,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lat: f64,
    #[serde(with = "crate::json::num")]
    #[ts(as = "_")]
    pub lng: f64,
    #[serde(default, with = "crate::json::opt_num")]
    #[ts(as = "_")]
    pub num_species: Option<f64>,
    #[serde(default, with = "crate::json::opt_num")]
    #[ts(as = "_")]
    pub num_checklists: Option<f64>,
}

#[derive(Deserialize, TS)]
#[ts(export, rename = "OpenBirdingHotspotLookupResponse")]
struct LookupResponse {
    items: Vec<OpenBirdingHotspot>,
}

pub fn api_url(state: &AppState) -> AppResult<&str> {
    state.config.openbirding_api_url.as_deref().ok_or_else(|| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "OpenBirding API is not configured",
        )
    })
}

pub async fn lookup_hotspots(
    state: &AppState,
    ids: &[String],
) -> AppResult<Vec<OpenBirdingHotspot>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let base = api_url(state)?;
    let response = state
        .http
        .post(format!("{base}/api/v1/hotspots/lookup"))
        .json(&json!({ "ids": ids }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            StatusCode::BAD_GATEWAY,
            "Failed to look up hotspots",
        ));
    }
    let data: LookupResponse = response.json().await?;
    Ok(data.items)
}
