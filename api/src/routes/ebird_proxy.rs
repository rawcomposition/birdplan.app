use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::AppResult;
use crate::json::js_numbers;
use crate::state::SharedState;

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

async fn proxy(
    State(state): State<SharedState>,
    Path(path): Path<String>,
    RawQuery(query): RawQuery,
) -> AppResult<Response> {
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
}
