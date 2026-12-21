use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::http::query_param;
use crate::state::SharedState;

pub fn router() -> Router<SharedState> {
    Router::new().route("/", get(taxonomy))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EbirdTaxon {
    com_name: String,
    species_code: String,
    sci_name: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaxonomySpecies {
    pub name: String,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sci_name: Option<String>,
}

async fn taxonomy(
    State(state): State<SharedState>,
    RawQuery(query): RawQuery,
) -> AppResult<Json<Vec<TaxonomySpecies>>> {
    let url = format!(
        "https://api.ebird.org/v2/ref/taxonomy/ebird?fmt=json&cat=species&key={}",
        state.config.ebird_api_key
    );
    let response = state.http.get(url).send().await?;

    let status = response.status();
    if !status.is_success() {
        let status_code =
            StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        return Err(AppError::new(
            status_code,
            format!(
                "Failed to fetch taxonomy: {}",
                status.canonical_reason().unwrap_or_default()
            ),
        ));
    }

    let data: Vec<EbirdTaxon> = response.json().await?;
    let with_sci_name = query_param(query.as_deref(), "sciName").as_deref() == Some("1");

    let simplified = data
        .into_iter()
        .map(|item| TaxonomySpecies {
            name: item.com_name,
            code: item.species_code,
            sci_name: with_sci_name.then_some(item.sci_name),
        })
        .collect();

    Ok(Json(simplified))
}
