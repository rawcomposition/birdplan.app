use chrono::NaiveDate;

use crate::mapbox::get_travel_time;
use crate::models::itinerary::{Day, ItineraryLocation, TravelData};
use crate::models::trip::{CustomMarker, Hotspot};
use crate::state::AppState;
use crate::utils::{js_round, most_frequent_value};

const DEFAULT_METHOD: &str = "driving";

pub fn densify_itinerary(itinerary: &[Day], day_ids: Option<&[String]>) -> Vec<Day> {
    let Some(day_ids) = day_ids.filter(|ids| !ids.is_empty()) else {
        return itinerary.to_vec();
    };
    let length = itinerary.len().max(day_ids.len());
    (0..length)
        .map(|index| {
            itinerary.get(index).cloned().unwrap_or_else(|| Day {
                id: day_ids[index].clone(),
                notes: None,
                locations: Vec::new(),
            })
        })
        .collect()
}

fn parse_date_ms(value: &str) -> Option<i64> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|at| at.and_utc().timestamp_millis())
        .or_else(|| crate::time::to_ms(value))
}

pub fn day_count_for_dates(start_date: Option<&str>, end_date: Option<&str>) -> i64 {
    let (Some(start), Some(end)) = (
        start_date.filter(|d| !d.is_empty()),
        end_date.filter(|d| !d.is_empty()),
    ) else {
        return 0;
    };
    let (Some(start), Some(end)) = (parse_date_ms(start), parse_date_ms(end)) else {
        return 0;
    };
    (js_round((end - start) as f64 / 86_400_000.0) + 1.0) as i64
}

pub fn prune_itinerary_to_dates(
    itinerary: &[Day],
    start_date: Option<&str>,
    end_date: Option<&str>,
) -> Vec<Day> {
    let count = day_count_for_dates(start_date, end_date);
    if count == 0 {
        return itinerary.to_vec();
    }
    let len = itinerary.len() as i64;
    let end = if count > 0 {
        count.min(len)
    } else {
        (len + count).max(0)
    };
    itinerary[..end as usize].to_vec()
}

#[derive(Debug, Clone)]
struct TravelDataRef {
    from_id: String,
    to_id: String,
    method: String,
    distance: f64,
    time: f64,
}

fn non_zero(value: Option<f64>) -> Option<f64> {
    value.filter(|v| *v != 0.0 && !v.is_nan())
}

fn all_travel_data(itinerary: &[Day], updated_day: &Day) -> Vec<TravelDataRef> {
    itinerary
        .iter()
        .flat_map(|day| {
            if day.id == updated_day.id {
                updated_day.locations.as_slice()
            } else {
                day.locations.as_slice()
            }
        })
        .filter_map(|location| {
            let travel = location.travel.as_ref()?;
            let from_id = travel.location_id.clone().filter(|id| !id.is_empty())?;
            if location.location_id.is_empty() {
                return None;
            }
            let method = travel.method.clone().filter(|m| !m.is_empty())?;
            Some(TravelDataRef {
                from_id,
                to_id: location.location_id.clone(),
                method,
                distance: non_zero(travel.distance)?,
                time: non_zero(travel.time)?,
            })
        })
        .collect()
}

fn find_point(
    id: &str,
    hotspots: &[Hotspot],
    markers: &[CustomMarker],
) -> Option<(String, f64, f64)> {
    hotspots
        .iter()
        .find(|h| h.id == id)
        .map(|h| (h.name.clone(), h.lat, h.lng))
        .or_else(|| {
            markers
                .iter()
                .find(|m| m.id == id)
                .map(|m| (m.name.clone(), m.lat, m.lng))
        })
}

fn travel(distance: f64, time: f64, method: &str, location_id: &str) -> TravelData {
    TravelData {
        distance: Some(distance),
        time: Some(time),
        method: Some(method.to_string()),
        location_id: Some(location_id.to_string()),
        is_deleted: None,
    }
}

pub async fn update_day_travel_times(
    state: &AppState,
    itinerary: &[Day],
    hotspots: &[Hotspot],
    markers: &[CustomMarker],
    day: Day,
) -> Day {
    let existing_methods: Vec<Option<String>> = day
        .locations
        .iter()
        .map(|it| {
            it.travel
                .as_ref()
                .and_then(|t| t.method.clone())
                .filter(|m| !m.is_empty())
        })
        .collect();
    let default_method = most_frequent_value(&existing_methods);
    let other_travel_data = all_travel_data(itinerary, &day);

    let updates = day.locations.iter().enumerate().map(|(index, location)| {
        let previous = index.checked_sub(1).and_then(|i| day.locations.get(i));
        let default_method = default_method.as_deref();
        let other_travel_data = &other_travel_data;
        async move {
            let mut it = ItineraryLocation {
                travel: None,
                ..location.clone()
            };
            let Some(from_location) = previous else {
                return it;
            };
            let existing = location.travel.as_ref();
            let from_id = from_location.location_id.as_str();
            let to_id = location.location_id.as_str();
            let method = existing
                .and_then(|t| t.method.as_deref())
                .filter(|m| !m.is_empty())
                .or(default_method)
                .unwrap_or(DEFAULT_METHOD)
                .to_string();
            if from_id.is_empty() || to_id.is_empty() {
                return it;
            }

            if let Some(existing) = existing
                && existing.is_deleted == Some(true)
                && existing.location_id.as_deref() == Some(from_id)
            {
                it.travel = Some(existing.clone());
                return it;
            }

            if from_id == to_id {
                it.travel = Some(travel(0.0, 0.0, &method, from_id));
                return it;
            }

            if let Some(other) = other_travel_data
                .iter()
                .find(|d| d.from_id == from_id && d.to_id == to_id && d.method == method)
            {
                it.travel = Some(travel(other.distance, other.time, &method, from_id));
                return it;
            }

            let (Some((from_name, lat1, lng1)), Some((to_name, lat2, lng2))) = (
                find_point(from_id, hotspots, markers),
                find_point(to_id, hotspots, markers),
            ) else {
                return it;
            };

            let label = |name: String| {
                if name.is_empty() {
                    "marker".to_string()
                } else {
                    name
                }
            };
            tracing::info!(
                "Calculating travel time from {} to {}",
                label(from_name),
                label(to_name)
            );
            if let Some(data) = get_travel_time(state, &method, lat1, lng1, lat2, lng2).await
                && data.distance != 0.0
                && data.time != 0.0
            {
                it.travel = Some(travel(data.distance, data.time, &method, from_id));
            }
            it
        }
    });

    let locations = futures::future::join_all(updates).await;
    Day { locations, ..day }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(id: &str) -> Day {
        Day {
            id: id.into(),
            notes: None,
            locations: Vec::new(),
        }
    }

    #[test]
    fn densify_fills_missing_days() {
        let existing = vec![day("a")];
        let ids = vec!["x".to_string(), "y".to_string(), "z".to_string()];
        let days = densify_itinerary(&existing, Some(&ids));
        let ids: Vec<&str> = days.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "y", "z"]);
        assert_eq!(densify_itinerary(&existing, None).len(), 1);
    }

    #[test]
    fn prune_keeps_days_within_dates() {
        let existing = vec![day("a"), day("b"), day("c")];
        assert_eq!(
            day_count_for_dates(Some("2026-03-01"), Some("2026-03-02")),
            2
        );
        assert_eq!(day_count_for_dates(Some("2026-03-01"), None), 0);
        assert_eq!(
            prune_itinerary_to_dates(&existing, Some("2026-03-01"), Some("2026-03-02")).len(),
            2
        );
        assert_eq!(prune_itinerary_to_dates(&existing, None, None).len(), 3);
        assert_eq!(
            prune_itinerary_to_dates(&existing, Some("2026-03-03"), Some("2026-03-01")).len(),
            2
        );
    }

    #[test]
    fn travel_data_index_skips_incomplete_entries() {
        let mut first = day("d1");
        first.locations.push(ItineraryLocation {
            id: "l1".into(),
            kind: "hotspot".into(),
            location_id: "B".into(),
            travel: Some(travel(10.0, 5.0, "walking", "A")),
        });
        first.locations.push(ItineraryLocation {
            id: "l2".into(),
            kind: "hotspot".into(),
            location_id: "C".into(),
            travel: Some(travel(0.0, 0.0, "walking", "B")),
        });
        let refs = all_travel_data(&[first], &day("other"));
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].from_id, "A");
        assert_eq!(refs[0].to_id, "B");
    }
}
