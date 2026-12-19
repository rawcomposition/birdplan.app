use std::collections::HashMap;

use serde::Deserialize;

use crate::error::AppResult;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EbirdTaxon {
    species_code: String,
    sci_name: String,
    category: String,
    #[serde(default)]
    report_as: Option<String>,
}

pub async fn sci_names_to_codes(state: &AppState, sci_names: &[String]) -> AppResult<Vec<String>> {
    let url = format!(
        "https://api.ebird.org/v2/ref/taxonomy/ebird?fmt=json&cat=species,form&key={}",
        state.config.ebird_api_key
    );
    let taxonomy: Vec<EbirdTaxon> = state.http.get(url).send().await?.json().await?;
    let by_sci_name: HashMap<String, String> = taxonomy
        .into_iter()
        .filter(|taxon| {
            taxon.category == "species" || taxon.report_as.as_deref().is_none_or(str::is_empty)
        })
        .map(|taxon| (taxon.sci_name, taxon.species_code))
        .collect();

    Ok(sci_names
        .iter()
        .filter_map(|name| by_sci_name.get(name))
        .filter(|code| !code.is_empty())
        .cloned()
        .collect())
}
