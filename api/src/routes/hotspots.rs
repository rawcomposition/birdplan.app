use std::collections::HashMap;
use std::sync::LazyLock;

use axum::extract::{Path, RawQuery};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::Datelike;
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use url::Url;

use crate::error::{AppError, AppResult};
use crate::http::query_param;
use crate::json::js_numbers;
use crate::state::SharedState;

const GOOGLEBOT_USER_AGENT: &str =
    "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";
const MAX_REDIRECTS: usize = 6;
const ONE_HOUR: u32 = 60 * 60;

static NO_REDIRECT_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    crate::http::outbound_client()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("failed to build HTTP client")
});

pub fn router() -> Router<SharedState> {
    Router::new().route("/{hotspot_id}/obs", get(hotspot_obs))
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HotspotObservation {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    pub checklist_id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    pub count: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    pub date: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    pub evidence: Option<Value>,
}

fn host_key(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    }
}

async fn fetch_following_cookie_redirects(url: &str) -> AppResult<reqwest::Response> {
    let mut cookies_by_host: HashMap<String, IndexMap<String, String>> = HashMap::new();
    let mut current =
        Url::parse(url).map_err(|err| AppError::internal(format!("Invalid URL {url}: {err}")))?;

    for _ in 0..=MAX_REDIRECTS {
        let cookies = cookies_by_host.entry(host_key(&current)).or_default();
        let cookie_header = cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");

        let mut request = NO_REDIRECT_CLIENT
            .get(current.as_str())
            .header(header::USER_AGENT, GOOGLEBOT_USER_AGENT);
        if !cookie_header.is_empty() {
            request = request.header(header::COOKIE, cookie_header);
        }
        let response = request.send().await?;

        for set_cookie in response.headers().get_all(header::SET_COOKIE) {
            let set_cookie = String::from_utf8_lossy(set_cookie.as_bytes());
            let pair = set_cookie.split(';').next().unwrap_or_default();
            if let Some(separator) = pair.find('=').filter(|&separator| separator > 0) {
                cookies.insert(
                    pair[..separator].trim().to_string(),
                    pair[separator + 1..].trim().to_string(),
                );
            }
        }

        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(header::LOCATION)
            .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
            .filter(|location| !location.is_empty());
        let Some(location) = location.filter(|_| (300..400).contains(&status)) else {
            return Ok(response);
        };
        current = current
            .join(&location)
            .map_err(|err| AppError::internal(format!("Invalid redirect {location}: {err}")))?;
    }

    Err(AppError::new(
        StatusCode::BAD_GATEWAY,
        "Too many redirects from eBird",
    ))
}

async fn hotspot_obs(
    Path(hotspot_id): Path<String>,
    RawQuery(raw_query): RawQuery,
) -> AppResult<Response> {
    let species_code =
        query_param(raw_query.as_deref(), "speciesCode").unwrap_or_else(|| "undefined".to_string());

    let year = chrono::Local::now().year();
    let url = format!(
        "https://ebird.org/mapServices/getLocInfo.do?fmt=json&locID={hotspot_id}&speciesCodes={species_code}&evidSort=false&excludeExX=false&excludeExAll=false&byr=1900&eyr={year}&yr=all&bmo=1&emo=12"
    );

    let response = fetch_following_cookie_redirects(&url).await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            StatusCode::BAD_GATEWAY,
            "Failed to load eBird observations",
        ));
    }

    let bytes = response.bytes().await?;
    let data: Value = serde_json::from_slice(&bytes)?;
    let info_list = match data.get("infoList") {
        Some(Value::Array(items)) => items,
        _ => {
            return Err(AppError::internal(format!(
                "Unexpected eBird response: infoList missing or not an array in {data}"
            )));
        }
    };

    let formatted = info_list
        .iter()
        .map(|info| {
            if info.is_null() {
                return Err(AppError::internal(
                    "TypeError: Cannot read properties of null (reading 'subID')",
                ));
            }
            let get = |key: &str| info.get(key).cloned().map(js_numbers);
            Ok(HotspotObservation {
                checklist_id: get("subID"),
                count: get("howMany"),
                date: get("obsDt"),
                evidence: get("evidence"),
            })
        })
        .collect::<AppResult<Vec<_>>>()?;

    let mut response = Json(formatted).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_str(&format!("public, max-age={ONE_HOUR}, s-maxage={ONE_HOUR}"))
            .expect("valid header value"),
    );
    Ok(response)
}
