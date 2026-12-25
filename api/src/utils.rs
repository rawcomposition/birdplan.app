use std::collections::HashMap;
use std::sync::LazyLock;

use chrono::Duration;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use rand::RngExt;
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use crate::config::INVITE_EXPIRATION_DAYS;
use crate::error::{AppError, AppResult};
use crate::ids::{is_client_id, nano_id_with_length};
use crate::json::js_number_string;
use crate::models::trip::{Bounds, LngLat};
use crate::state::AppState;
use crate::time;

const MAX_CUSTOM_AREA_POINTS: usize = 200;
const MAX_REGIONS: usize = 100;

const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

static FILE_NAME_INVALID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^a-zA-Z0-9_-]").unwrap());
static WHITESPACE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

pub fn js_round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

pub fn encode_uri_component(value: &str) -> String {
    utf8_percent_encode(value, URI_COMPONENT).to_string()
}

pub fn parse_client_id(value: Option<&Value>) -> AppResult<String> {
    match value.and_then(Value::as_str) {
        Some(id) if is_client_id(id) => Ok(id.to_string()),
        _ => Err(AppError::bad_request("Invalid ID")),
    }
}

pub struct InviteToken {
    pub invite_token: String,
    pub invite_expires_at: String,
}

pub fn new_invite_token() -> InviteToken {
    InviteToken {
        invite_token: nano_id_with_length(40),
        invite_expires_at: time::from_now(Duration::days(INVITE_EXPIRATION_DAYS)),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegionInfo {
    bounds: Bounds,
}

pub fn is_region_code(region: &str) -> bool {
    !region.is_empty()
        && region
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub async fn get_bounds(state: &AppState, region_string: &str) -> AppResult<Bounds> {
    let regions: Vec<&str> = region_string.split(',').collect();
    if regions.len() > MAX_REGIONS {
        return Err(AppError::bad_request(format!(
            "A trip can have at most {MAX_REGIONS} regions"
        )));
    }
    if !regions.iter().copied().all(is_region_code) {
        return Err(AppError::bad_request("Invalid region"));
    }
    let requests = regions.into_iter().map(|region| {
        let url = format!(
            "https://api.ebird.org/v2/ref/region/info/{region}?key={}",
            state.config.ebird_api_key
        );
        async move {
            let info: RegionInfo = state.http.get(url).send().await?.json().await?;
            AppResult::Ok(info.bounds)
        }
    });
    let results = futures::future::try_join_all(requests).await?;
    Ok(results.into_iter().fold(
        Bounds {
            min_x: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            min_y: f64::INFINITY,
            max_y: f64::NEG_INFINITY,
        },
        |acc, bounds| Bounds {
            min_x: acc.min_x.min(bounds.min_x),
            max_x: acc.max_x.max(bounds.max_x),
            min_y: acc.min_y.min(bounds.min_y),
            max_y: acc.max_y.max(bounds.max_y),
        },
    ))
}

fn as_lng_lat(value: &Value) -> Option<LngLat> {
    let pair = value.as_array().filter(|pair| pair.len() == 2)?;
    let lng = pair[0].as_f64().filter(|n| n.is_finite())?;
    let lat = pair[1].as_f64().filter(|n| n.is_finite())?;
    (lng.abs() <= 180.0 && lat.abs() <= 90.0).then_some([lng, lat])
}

pub fn parse_custom_area(value: Option<&Value>) -> AppResult<Option<Vec<LngLat>>> {
    let Some(value) = value.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let invalid = || AppError::bad_request("Invalid custom area");
    let points = value.as_array().ok_or_else(invalid)?;
    if points.len() < 3 || points.len() > MAX_CUSTOM_AREA_POINTS {
        return Err(invalid());
    }
    let round = |n: f64| js_round(n * 1e5) / 1e5;
    points
        .iter()
        .map(|point| as_lng_lat(point).map(|[lng, lat]| [round(lng), round(lat)]))
        .collect::<Option<Vec<_>>>()
        .map(Some)
        .ok_or_else(invalid)
}

pub fn get_area_bounds(area: &[LngLat]) -> Bounds {
    area.iter().fold(
        Bounds {
            min_x: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            min_y: f64::INFINITY,
            max_y: f64::NEG_INFINITY,
        },
        |acc, [lng, lat]| Bounds {
            min_x: acc.min_x.min(*lng),
            max_x: acc.max_x.max(*lng),
            min_y: acc.min_y.min(*lat),
            max_y: acc.max_y.max(*lat),
        },
    )
}

pub fn google_place_url(lat: f64, lng: f64, place_id: Option<&str>) -> String {
    let (lat, lng) = (js_number_string(lat), js_number_string(lng));
    match place_id {
        Some(place_id) => format!(
            "https://www.google.com/maps/search/?api=1&query={lat},{lng}&query_place_id={place_id}"
        ),
        None => format!("https://www.google.com/maps/search/?api=1&query={lat},{lng}"),
    }
}

pub fn sanitize_file_name(file_name: &str) -> String {
    let sanitized = FILE_NAME_INVALID_RE.replace_all(file_name, " ");
    WHITESPACE_RE
        .replace_all(&sanitized, " ")
        .trim()
        .to_string()
}

pub fn month_range(start_month: i64, end_month: i64) -> Vec<i64> {
    let mut months = Vec::new();
    let mut month = start_month;
    loop {
        months.push(month);
        if month == end_month || months.len() >= 12 {
            break;
        }
        month = if month == 12 { 1 } else { month + 1 };
    }
    months
}

pub fn js_to_fixed(value: f64, digits: usize) -> String {
    if !value.is_finite() {
        return js_number_string(value);
    }
    let negative = value < 0.0;
    let exact = format!("{:.1100}", value.abs());
    let (int_part, frac_part) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut kept: Vec<u8> = int_part
        .bytes()
        .chain(frac_part.bytes().take(digits))
        .map(|b| b - b'0')
        .collect();
    if frac_part.as_bytes().get(digits).is_some_and(|d| *d >= b'5') {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, 1);
                break;
            }
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let int_len = kept.len() - digits;
    let mut out: String = kept[..int_len]
        .iter()
        .map(|d| char::from(b'0' + d))
        .collect();
    if digits > 0 {
        out.push('.');
        out.extend(kept[int_len..].iter().map(|d| char::from(b'0' + d)));
    }
    let is_zero = kept.iter().all(|d| *d == 0);
    if negative && !is_zero {
        out.insert(0, '-');
    }
    out
}

pub fn compute_frequency(obs: &[f64], samples: &[f64], months: &[i64]) -> f64 {
    let at = |values: &[f64], month: i64| {
        usize::try_from(month - 1)
            .ok()
            .and_then(|i| values.get(i))
            .copied()
            .filter(|v| !v.is_nan())
            .unwrap_or(0.0)
    };
    let total_obs: f64 = months.iter().map(|m| at(obs, *m)).sum();
    let total_samples: f64 = months.iter().map(|m| at(samples, *m)).sum();
    if total_samples == 0.0 {
        return 0.0;
    }
    js_to_fixed((total_obs / total_samples) * 100.0, 1)
        .parse()
        .unwrap_or(0.0)
}

pub fn generate_open_birding_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000))
}

pub fn most_frequent_value(values: &[Option<String>]) -> Option<String> {
    let mut order: Vec<&str> = Vec::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for value in values.iter().flatten().filter(|v| !v.is_empty()) {
        let count = counts.entry(value.as_str()).or_insert(0);
        if *count == 0 {
            order.push(value.as_str());
        }
        *count += 1;
    }
    order.sort_by(|a, b| counts[b].cmp(&counts[a]));
    order.first().map(|value| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rounds_like_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-2.6), -3.0);
        assert_eq!(js_round(0.49), 0.0);
    }

    #[test]
    fn to_fixed_rounds_half_up_on_exact_value() {
        assert_eq!(js_to_fixed(0.25, 1), "0.3");
        assert_eq!(js_to_fixed(1.005, 2), "1.00");
        assert_eq!(js_to_fixed(12.25, 1), "12.3");
        assert_eq!(js_to_fixed(99.96, 1), "100.0");
        assert_eq!(js_to_fixed(0.0, 1), "0.0");
        assert_eq!(js_to_fixed(-1.25, 1), "-1.3");
    }

    #[test]
    fn frequency_over_month_range() {
        let obs = vec![1.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0];
        let samples = vec![
            10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0,
        ];
        assert_eq!(month_range(11, 2), vec![11, 12, 1, 2]);
        assert_eq!(month_range(3, 3), vec![3]);
        assert_eq!(compute_frequency(&obs, &samples, &month_range(12, 2)), 20.0);
        assert_eq!(compute_frequency(&obs, &[], &[1]), 0.0);
        assert_eq!(compute_frequency(&[1.0], &[3.0], &[1]), 33.3);
    }

    #[test]
    fn custom_area_validation() {
        assert_eq!(parse_custom_area(None).unwrap(), None);
        assert_eq!(parse_custom_area(Some(&Value::Null)).unwrap(), None);
        let area = json!([[1.123456, 2.0], [3.0, 4.000004], [5.0, 6.0]]);
        assert_eq!(
            parse_custom_area(Some(&area)).unwrap(),
            Some(vec![[1.12346, 2.0], [3.0, 4.0], [5.0, 6.0]])
        );
        assert!(parse_custom_area(Some(&json!([[1, 2], [3, 4]]))).is_err());
        assert!(parse_custom_area(Some(&json!([[1, 2], [3, 4], [181, 0]]))).is_err());
        assert!(parse_custom_area(Some(&json!("nope"))).is_err());
        let bounds = get_area_bounds(&[[1.0, 2.0], [-3.0, 4.0], [5.0, -6.0]]);
        assert_eq!(
            (bounds.min_x, bounds.max_x, bounds.min_y, bounds.max_y),
            (-3.0, 5.0, -6.0, 4.0)
        );
    }

    #[test]
    fn misc_helpers() {
        assert_eq!(
            sanitize_file_name("  My Trip: 2026/Peru! "),
            "My Trip 2026 Peru"
        );
        assert_eq!(encode_uri_component("a b?c~(d)"), "a%20b%3Fc~(d)");
        assert_eq!(
            most_frequent_value(&[
                None,
                Some("walking".into()),
                Some("driving".into()),
                Some("driving".into())
            ]),
            Some("driving".into())
        );
        assert_eq!(
            most_frequent_value(&[Some("walking".into()), Some("driving".into())]),
            Some("walking".into())
        );
        assert_eq!(most_frequent_value(&[None]), None);
        assert!(parse_client_id(Some(&json!("abcdefghijklmnop"))).is_ok());
        assert!(parse_client_id(Some(&json!("short"))).is_err());
        assert_eq!(
            google_place_url(1.5, -2.0, None),
            "https://www.google.com/maps/search/?api=1&query=1.5,-2"
        );
    }
}
