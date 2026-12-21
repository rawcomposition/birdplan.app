use serde::Deserialize;

use crate::json::js_number_string;
use crate::models::trip::{Bounds, LngLat};
use crate::state::AppState;
use crate::utils::{encode_uri_component, js_round};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelTime {
    pub time: f64,
    pub distance: f64,
}

#[derive(Deserialize)]
struct MatrixResponse {
    durations: Option<Vec<Vec<Option<f64>>>>,
    distances: Option<Vec<Vec<Option<f64>>>>,
}

fn matrix_value(matrix: &Option<Vec<Vec<Option<f64>>>>) -> Option<f64> {
    matrix.as_ref()?.first()?.get(1).copied().flatten()
}

pub async fn get_travel_time(
    state: &AppState,
    method: &str,
    lat1: f64,
    lng1: f64,
    lat2: f64,
    lng2: f64,
) -> Option<TravelTime> {
    if !method
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return None;
    }
    let url = format!(
        "https://api.mapbox.com/directions-matrix/v1/mapbox/{method}/{},{};{},{}",
        js_number_string(lng1),
        js_number_string(lat1),
        js_number_string(lng2),
        js_number_string(lat2)
    );
    let result = async {
        let response = state
            .http
            .get(url)
            .query(&[
                ("sources", "0"),
                ("annotations", "duration,distance"),
                ("access_token", state.config.mapbox_server_key.as_str()),
            ])
            .send()
            .await?
            .error_for_status()?;
        response.json::<MatrixResponse>().await
    }
    .await;

    match result {
        Ok(matrix) => {
            let duration = matrix_value(&matrix.durations).filter(|d| *d != 0.0)?;
            let distance = matrix_value(&matrix.distances).filter(|d| *d != 0.0)?;
            Some(TravelTime {
                time: duration / 60.0,
                distance,
            })
        }
        Err(err) => {
            tracing::info!("Error getting travel time {}", err.without_url());
            None
        }
    }
}

pub fn encode_polyline(points: &[LngLat]) -> String {
    fn encode_value(value: i64, out: &mut String) {
        let mut remaining = if value < 0 { !(value << 1) } else { value << 1 };
        while remaining >= 0x20 {
            out.push(char::from(
                (((0x20 | (remaining & 0x1f)) + 63) & 0xff) as u8,
            ));
            remaining >>= 5;
        }
        out.push(char::from(((remaining + 63) & 0xff) as u8));
    }

    let mut encoded = String::new();
    let (mut prev_lat, mut prev_lng) = (0i64, 0i64);
    for [lng, lat] in points {
        let next_lat = js_round(lat * 1e5) as i64;
        let next_lng = js_round(lng * 1e5) as i64;
        encode_value(next_lat - prev_lat, &mut encoded);
        encode_value(next_lng - prev_lng, &mut encoded);
        prev_lat = next_lat;
        prev_lng = next_lng;
    }
    encoded
}

pub fn trip_image_url(state: &AppState, bounds: &Bounds, custom_area: Option<&[LngLat]>) -> String {
    let overlay = match custom_area {
        Some(area) if !area.is_empty() => {
            let mut closed = area.to_vec();
            closed.push(area[0]);
            format!(
                "path-2+2563eb-1+2563eb-0.15({})/",
                encode_uri_component(&encode_polyline(&closed))
            )
        }
        _ => String::new(),
    };
    format!(
        "https://api.mapbox.com/styles/v1/mapbox/outdoors-v11/static/{overlay}[{},{},{},{}]/300x185@2x?access_token={}&padding=30",
        js_number_string(bounds.min_x),
        js_number_string(bounds.min_y),
        js_number_string(bounds.max_x),
        js_number_string(bounds.max_y),
        state.config.mapbox_server_key
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_google_polyline_example() {
        let points = [[-120.2, 38.5], [-120.95, 40.7], [-126.453, 43.252]];
        assert_eq!(encode_polyline(&points), "_p~iF~ps|U_ulLnnqC_mqNvxq`@");
    }
}
