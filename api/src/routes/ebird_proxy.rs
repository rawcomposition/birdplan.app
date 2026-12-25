use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::{AppError, AppResult};
use crate::json::js_numbers;
use crate::state::SharedState;
use crate::utils::is_region_code;

pub fn router() -> Router<SharedState> {
    Router::new().route("/{*path}", get(proxy))
}

pub async fn missing_path() -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": "Path parameter is required" })),
    )
        .into_response()
}

fn query_pairs(query: Option<&str>) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (name, value) in url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
        if !name.is_empty() && !pairs.iter().any(|(existing, _)| *existing == name) {
            pairs.push((name.into_owned(), value.into_owned()));
        }
    }
    pairs
}

fn upstream_query(query: Option<&str>, api_key: &str) -> String {
    let mut pairs = query_pairs(query);
    if !api_key.is_empty() {
        match pairs.iter_mut().find(|(name, _)| name == "key") {
            Some((_, value)) => *value = api_key.to_string(),
            None => pairs.push(("key".into(), api_key.to_string())),
        }
    }
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish()
}

fn is_allowed_path(path: &str) -> bool {
    let is_region_list = |value: &str| value.split(',').all(is_region_code);
    match path.split('/').collect::<Vec<_>>()[..] {
        [
            "ref",
            "region",
            "list",
            "country" | "subnational1" | "subnational2",
            parent,
        ] => is_region_code(parent),
        ["data", "obs", region, "recent", species] => {
            is_region_list(region) && is_region_code(species)
        }
        ["product", "lists", region] => is_region_list(region),
        _ => false,
    }
}

async fn proxy(
    State(state): State<SharedState>,
    Path(path): Path<String>,
    RawQuery(query): RawQuery,
) -> AppResult<Response> {
    if !is_allowed_path(&path) {
        return Err(AppError::not_found("Not Found"));
    }
    let search = upstream_query(query.as_deref(), &state.config.ebird_api_key);
    let url = format!("https://api.ebird.org/v2/{path}?{search}");

    let response = state.http.get(url).send().await?;
    let status = StatusCode::from_u16(response.status().as_u16())
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let data: Value = response.json().await?;

    Ok((status, Json(js_numbers(data))).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_keeps_first_value_and_overrides_key() {
        assert_eq!(
            upstream_query(Some("fmt=json&fmt=csv&key=x&a+b=c%20d&=skip"), "secret"),
            "fmt=json&key=secret&a+b=c+d"
        );
        assert_eq!(upstream_query(None, "secret"), "key=secret");
        assert_eq!(upstream_query(Some("back=7"), ""), "back=7");
    }

    #[test]
    fn only_paths_the_frontend_uses_are_allowed() {
        for path in [
            "ref/region/list/country/world",
            "ref/region/list/subnational2/US-CA",
            "data/obs/US-CA-001,US-CA-013/recent/amerob",
            "product/lists/L123456",
        ] {
            assert!(is_allowed_path(path), "{path}");
        }
        for path in [
            "ref/taxonomy/ebird",
            "ref/region/info/US",
            "ref/region/list/other/US",
            "data/obs/US/recent",
            "data/obs/US/recent/..",
            "data/obs/US?x=1/recent/amerob",
            "product/lists/US/extra",
            "product/lists/",
        ] {
            assert!(!is_allowed_path(path), "{path}");
        }
    }
}
