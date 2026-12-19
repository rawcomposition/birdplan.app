use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::error::AppResult;
use crate::state::SharedState;

const CACHE_SECONDS: u32 = 600;

pub fn router() -> Router<SharedState> {
    Router::new().route("/{region}/species", get(species))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EbirdObservation {
    species_code: String,
    com_name: String,
    obs_dt: String,
    sub_id: String,
    how_many: Option<f64>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SpeciesObservation {
    pub code: String,
    pub name: String,
    pub date: String,
    pub checklist_id: String,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::json::opt_num")]
    #[ts(optional, as = "Option<f64>")]
    pub count: Option<f64>,
}

async fn species(
    State(state): State<SharedState>,
    Path(region): Path<String>,
) -> AppResult<Response> {
    let url = format!(
        "https://api.ebird.org/v2/data/obs/{region}/recent?fmt=json&cat=species&includeProvisional=true&back=30&key={}",
        state.config.ebird_api_key
    );
    let response = state.http.get(url).send().await?;

    let status = response.status();
    if !status.is_success() {
        let error = format!(
            "Unable to load recent species: {}",
            status.canonical_reason().unwrap_or_default()
        );
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error })),
        )
            .into_response());
    }

    let observations: Vec<EbirdObservation> = response.json().await?;
    let mut seen = HashSet::new();
    let formatted: Vec<SpeciesObservation> = observations
        .into_iter()
        .filter(|obs| seen.insert(obs.species_code.clone()))
        .map(|obs| SpeciesObservation {
            code: obs.species_code,
            name: obs.com_name,
            date: obs.obs_dt,
            checklist_id: obs.sub_id,
            count: obs.how_many,
        })
        .collect();

    let cache_control = format!("public, max-age={CACHE_SECONDS}, s-maxage={CACHE_SECONDS}");
    Ok(([(header::CACHE_CONTROL, cache_control)], Json(formatted)).into_response())
}
