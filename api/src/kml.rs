use std::collections::HashMap;

use crate::json::js_number_string;
use crate::models::trip::{CustomMarker, HotspotFav, Trip};
use crate::utils::{google_place_url, js_round};

#[derive(Debug, Clone)]
pub struct HotspotTarget {
    pub name: String,
    pub code: Option<String>,
    pub frequency: f64,
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '>' => escaped.push_str("&gt;"),
            '<' => escaped.push_str("&lt;"),
            '\'' => escaped.push_str("&apos;"),
            '"' => escaped.push_str("&quot;"),
            '&' => escaped.push_str("&amp;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

fn blocks(count: f64) -> String {
    let filled = if count.is_finite() && count > 0.0 {
        count as usize
    } else {
        0
    };
    let empty = if count.is_finite() && count < 10.0 {
        (10.0 - count) as usize
    } else {
        0
    };
    "🟩".repeat(filled) + &"⬜".repeat(empty)
}

fn display_percent(value: f64) -> f64 {
    if value > 1.0 { js_round(value) } else { value }
}

fn targets_to_html(items: Option<&Vec<HotspotTarget>>) -> String {
    let Some(items) = items.filter(|items| !items.is_empty()) else {
        return String::new();
    };
    let mut html = String::from("<b>Targets</b><br/>");
    for it in items {
        let freq = display_percent(it.frequency);
        html.push_str(&format!(
            "<b>{}</b> ({}%)<br/>",
            it.name,
            js_number_string(freq)
        ));
        let bar = blocks(js_round(freq / 10.0));
        let code = match it.code.as_deref().filter(|c| !c.is_empty()) {
            Some(code) => format!(
                "<a href='merlinbirdid://species/{code}' style=\"text-decoration:none\">{bar} ℹ️</a>"
            ),
            None => bar,
        };
        html.push_str(&format!("{code}<br/><br/>"));
    }
    html
}

fn or_undefined(value: Option<&str>) -> &str {
    value.unwrap_or("undefined")
}

fn favs_to_html(favs: &[HotspotFav]) -> String {
    if favs.is_empty() {
        return String::new();
    }
    let mut sorted = favs.to_vec();
    sorted.sort_by(|a, b| match (a.percent, b.percent) {
        (Some(a), Some(b)) => b.partial_cmp(&a).unwrap_or(std::cmp::Ordering::Equal),
        _ => std::cmp::Ordering::Equal,
    });
    let mut html = String::from("<b>Favorites</b><br/>");
    for it in &sorted {
        let percent = it.percent.map(display_percent);
        let percent_text = percent.map_or("undefined".to_string(), js_number_string);
        html.push_str(&format!(
            "<b>{}</b> ({percent_text}% {})<br/>",
            or_undefined(it.name.as_deref()),
            or_undefined(it.range.as_deref())
        ));
        let bar = blocks(percent.map_or(f64::NAN, |p| js_round(p / 10.0)));
        html.push_str(&format!(
            "<a href='merlinbirdid://species/{}' style=\"text-decoration:none\">{bar} ℹ️</a><br/><br/>",
            or_undefined(it.code.as_deref())
        ));
    }
    html + "<br/><br/>"
}

fn notes_or_none(notes: Option<&str>) -> &str {
    notes.filter(|n| !n.is_empty()).unwrap_or("None")
}

fn placemark(name: &str, description: &str, lng: f64, lat: f64) -> String {
    let name_tag = if name.is_empty() {
        String::new()
    } else {
        format!("<name>{}</name>", escape(name))
    };
    let description_tag = if description.is_empty() {
        String::new()
    } else {
        format!("<description>{}</description>", escape(description))
    };
    format!(
        "<Placemark>{name_tag}{description_tag}<ExtendedData><Data name=\"name\"><value>{}</value></Data><Data name=\"description\"><value>{}</value></Data></ExtendedData><Point><coordinates>{},{}</coordinates></Point></Placemark>",
        escape(name),
        escape(description),
        js_number_string(lng),
        js_number_string(lat)
    )
}

fn marker_placemark(marker: &CustomMarker) -> String {
    let description = format!(
        "<b>Links</b><br/><a href={}>Directions</a><br/><br/><b>Notes</b><br/>{}",
        google_place_url(marker.lat, marker.lng, None),
        notes_or_none(marker.notes.as_deref())
    );
    placemark(&marker.name, &description, marker.lng, marker.lat)
}

pub fn trip_to_kml(trip: &Trip, hotspot_targets: &HashMap<String, Vec<HotspotTarget>>) -> String {
    let mut placemarks = String::new();
    for hotspot in &trip.hotspots {
        let description = format!(
            "<b>Links</b><br/><a href={}>Directions</a> • <a href='https://ebird.org/targets?r1={}&bmo=1&emo=12&r2=world&t2=life'>Targets</a><br/><br/><b>Notes</b><br/>{}<br/><br/>{}{}<br/><br/>",
            google_place_url(hotspot.lat, hotspot.lng, None),
            hotspot.id,
            notes_or_none(hotspot.notes.as_deref()),
            favs_to_html(&hotspot.favs),
            targets_to_html(hotspot_targets.get(&hotspot.id))
        );
        placemarks.push_str(&placemark(
            &hotspot.name,
            &description,
            hotspot.lng,
            hotspot.lat,
        ));
    }
    for marker in &trip.markers {
        placemarks.push_str(&marker_placemark(marker));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><kml xmlns=\"http://www.opengis.net/kml/2.2\"><Document>{placemarks}</Document></kml>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placemark_matches_tokml() {
        let marker = CustomMarker {
            id: "m1".into(),
            name: "Lodge & Cafe".into(),
            lat: 10.5,
            lng: -84.0,
            notes: None,
            icon: None,
            place_id: None,
            place_type: None,
            osm_type: None,
            osm_id: None,
        };
        assert_eq!(
            marker_placemark(&marker),
            "<Placemark><name>Lodge &amp; Cafe</name><description>&lt;b&gt;Links&lt;/b&gt;&lt;br/&gt;&lt;a href=https://www.google.com/maps/search/?api=1&amp;query=10.5,-84&gt;Directions&lt;/a&gt;&lt;br/&gt;&lt;br/&gt;&lt;b&gt;Notes&lt;/b&gt;&lt;br/&gt;None</description><ExtendedData><Data name=\"name\"><value>Lodge &amp; Cafe</value></Data><Data name=\"description\"><value>&lt;b&gt;Links&lt;/b&gt;&lt;br/&gt;&lt;a href=https://www.google.com/maps/search/?api=1&amp;query=10.5,-84&gt;Directions&lt;/a&gt;&lt;br/&gt;&lt;br/&gt;&lt;b&gt;Notes&lt;/b&gt;&lt;br/&gt;None</value></Data></ExtendedData><Point><coordinates>-84,10.5</coordinates></Point></Placemark>"
        );
    }

    #[test]
    fn target_bars() {
        let items = vec![HotspotTarget {
            name: "Toucan".into(),
            code: Some("toucan1".into()),
            frequency: 34.6,
        }];
        let expected = format!(
            "<b>Targets</b><br/><b>Toucan</b> (35%)<br/><a href='merlinbirdid://species/toucan1' style=\"text-decoration:none\">{}{} ℹ️</a><br/><br/>",
            "\u{1F7E9}".repeat(4),
            "\u{2B1C}".repeat(6)
        );
        assert_eq!(targets_to_html(Some(&items)), expected);
    }
}
