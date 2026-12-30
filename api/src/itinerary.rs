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

fn most_used_method(locations: &[ItineraryLocation]) -> Option<String> {
    let methods: Vec<Option<String>> = locations
        .iter()
        .map(|it| it.travel.as_ref().and_then(|t| t.method.clone()))
        .collect();
    most_frequent_value(&methods)
}

fn travel_method(existing: Option<&TravelData>, default_method: Option<&str>) -> String {
    existing
        .and_then(|t| t.method.as_deref())
        .filter(|m| !m.is_empty())
        .or(default_method)
        .unwrap_or(DEFAULT_METHOD)
        .to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    pub from_id: String,
    pub to_id: String,
    pub method: String,
}

impl Leg {
    fn pending_travel(&self) -> TravelData {
        travel(0.0, 0.0, &self.method, &self.from_id)
    }
}

pub fn reset_marker_travel(itinerary: &mut [Day], marker_id: &str) -> Vec<Leg> {
    let mut legs = Vec::new();
    for day in itinerary {
        let default_method = most_used_method(&day.locations);
        let mut previous_id = String::new();
        for location in &mut day.locations {
            let leg = Leg {
                from_id: std::mem::replace(&mut previous_id, location.location_id.clone()),
                to_id: location.location_id.clone(),
                method: travel_method(location.travel.as_ref(), default_method.as_deref()),
            };
            let travel_from_id = location
                .travel
                .as_ref()
                .and_then(|t| t.location_id.as_deref());
            if leg.from_id != marker_id
                && leg.to_id != marker_id
                && travel_from_id != Some(marker_id)
            {
                continue;
            }
            if let Some(travel) = &mut location.travel
                && travel.is_deleted == Some(true)
            {
                travel.time = None;
                travel.distance = None;
                continue;
            }
            if leg.from_id.is_empty() || leg.to_id.is_empty() {
                location.travel = None;
                continue;
            }
            location.travel = Some(leg.pending_travel());
            if leg.from_id != leg.to_id && !legs.contains(&leg) {
                legs.push(leg);
            }
        }
    }
    legs
}

pub fn apply_leg_travel(itinerary: &mut [Day], leg: &Leg, travel: Option<&TravelData>) {
    let pending = Some(leg.pending_travel());
    for location in itinerary.iter_mut().flat_map(|day| &mut day.locations) {
        if location.location_id == leg.to_id && location.travel == pending {
            location.travel = travel.cloned();
        }
    }
}

pub async fn fetch_leg_travel(
    state: &AppState,
    hotspots: &[Hotspot],
    markers: &[CustomMarker],
    leg: &Leg,
) -> Option<TravelData> {
    let (from_name, lat1, lng1) = find_point(&leg.from_id, hotspots, markers)?;
    let (to_name, lat2, lng2) = find_point(&leg.to_id, hotspots, markers)?;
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
    get_travel_time(state, &leg.method, lat1, lng1, lat2, lng2)
        .await
        .filter(|data| data.distance != 0.0 && data.time != 0.0)
        .map(|data| travel(data.distance, data.time, &leg.method, &leg.from_id))
}

pub async fn update_day_travel_times(
    state: &AppState,
    itinerary: &[Day],
    hotspots: &[Hotspot],
    markers: &[CustomMarker],
    day: Day,
) -> Day {
    let default_method = most_used_method(&day.locations);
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
            let method = travel_method(existing, default_method);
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

            let leg = Leg {
                from_id: from_id.to_string(),
                to_id: to_id.to_string(),
                method,
            };
            it.travel = fetch_leg_travel(state, hotspots, markers, &leg).await;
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

    fn stops(id: &str, stops: &[(&str, Option<TravelData>)]) -> Day {
        Day {
            locations: stops
                .iter()
                .enumerate()
                .map(|(index, (location_id, travel))| ItineraryLocation {
                    id: format!("{id}-{index}"),
                    kind: "marker".into(),
                    location_id: location_id.to_string(),
                    travel: travel.clone(),
                })
                .collect(),
            ..day(id)
        }
    }

    fn leg(from_id: &str, to_id: &str, method: &str) -> Leg {
        Leg {
            from_id: from_id.into(),
            to_id: to_id.into(),
            method: method.into(),
        }
    }

    fn deleted(travel: TravelData) -> TravelData {
        TravelData {
            is_deleted: Some(true),
            ..travel
        }
    }

    #[test]
    fn marker_reset_covers_its_legs_on_every_day() {
        let untouched = travel(3.0, 3.0, "driving", "B");
        let mut days = vec![
            stops(
                "d1",
                &[
                    ("A", None),
                    ("M", Some(travel(1.0, 1.0, "walking", "A"))),
                    ("B", Some(travel(2.0, 2.0, "cycling", "M"))),
                    ("C", Some(untouched.clone())),
                ],
            ),
            stops(
                "d2",
                &[("A", None), ("M", Some(travel(1.0, 1.0, "walking", "A")))],
            ),
            stops(
                "d3",
                &[("A", None), ("M", Some(travel(9.0, 9.0, "driving", "A")))],
            ),
        ];

        let legs = reset_marker_travel(&mut days, "M");

        assert_eq!(
            legs,
            vec![
                leg("A", "M", "walking"),
                leg("M", "B", "cycling"),
                leg("A", "M", "driving"),
            ]
        );
        assert_eq!(days[0].locations[3].travel, Some(untouched));
        let reusable = all_travel_data(&days, &days[0]);
        assert_eq!(reusable.len(), 1);
        assert_eq!(reusable[0].to_id, "C");

        let moved = travel(5.0, 6.0, "walking", "A");
        apply_leg_travel(&mut days, &legs[0], Some(&moved));
        apply_leg_travel(&mut days, &legs[1], None);
        assert_eq!(days[0].locations[1].travel, Some(moved.clone()));
        assert_eq!(days[0].locations[2].travel, None);
        assert_eq!(days[1].locations[1].travel, Some(moved));
        assert_eq!(
            days[2].locations[1].travel,
            Some(travel(0.0, 0.0, "driving", "A"))
        );
    }

    #[test]
    fn marker_reset_keeps_deleted_legs_deleted() {
        let mut days = vec![stops(
            "d1",
            &[
                ("A", None),
                ("M", Some(deleted(travel(1.0, 1.0, "walking", "A")))),
                ("B", Some(deleted(TravelData::default()))),
            ],
        )];

        assert!(reset_marker_travel(&mut days, "M").is_empty());

        assert_eq!(
            days[0].locations[1].travel,
            Some(TravelData {
                method: Some("walking".into()),
                location_id: Some("A".into()),
                ..deleted(TravelData::default())
            })
        );
        assert_eq!(
            days[0].locations[2].travel,
            Some(deleted(TravelData::default()))
        );
    }

    #[test]
    fn marker_reset_retries_legs_without_travel() {
        let mut days = vec![stops(
            "d1",
            &[
                ("A", None),
                ("B", Some(travel(1.0, 1.0, "cycling", "A"))),
                ("M", None),
                ("M", Some(travel(0.0, 0.0, "cycling", "M"))),
            ],
        )];

        assert_eq!(
            reset_marker_travel(&mut days, "M"),
            vec![leg("B", "M", "cycling")]
        );
        assert_eq!(
            days[0].locations[3].travel,
            Some(travel(0.0, 0.0, "cycling", "M"))
        );
    }

    #[test]
    fn marker_reset_ignores_other_places() {
        let mut days = vec![stops(
            "d1",
            &[("A", None), ("B", Some(travel(1.0, 1.0, "walking", "A")))],
        )];
        let before = days.clone();
        assert!(reset_marker_travel(&mut days, "M").is_empty());
        assert_eq!(days, before);
    }

    #[test]
    fn leg_travel_does_not_replace_concurrent_edits() {
        let edited = travel(4.0, 4.0, "walking", "A");
        let removed = deleted(travel(0.0, 0.0, "walking", "A"));
        let mut days = vec![
            stops("d1", &[("A", None), ("M", Some(edited))]),
            stops("d2", &[("A", None), ("M", Some(removed))]),
            stops("d3", &[("A", None), ("M", None)]),
        ];
        let before = days.clone();
        let late = travel(5.0, 6.0, "walking", "A");
        apply_leg_travel(&mut days, &leg("A", "M", "walking"), Some(&late));
        assert_eq!(days, before);
    }
}
