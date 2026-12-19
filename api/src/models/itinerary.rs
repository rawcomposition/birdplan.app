use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Day {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    #[serde(default)]
    pub locations: Vec<ItineraryLocation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItineraryLocation {
    pub id: String,
    #[serde(rename = "type")]
    #[ts(type = "\"hotspot\" | \"marker\"")]
    pub kind: String,
    pub location_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<TravelDataExport>")]
    pub travel: Option<TravelData>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TravelData {
    #[serde(
        default,
        with = "crate::json::opt_num",
        skip_serializing_if = "Option::is_none"
    )]
    pub time: Option<f64>,
    #[serde(
        default,
        with = "crate::json::opt_num",
        skip_serializing_if = "Option::is_none"
    )]
    pub distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_deleted: Option<bool>,
}

#[derive(TS)]
#[ts(
    export,
    rename = "TravelData",
    type = "{ time: number, distance: number, method: \"driving\" | \"walking\" | \"cycling\", locationId: string, isDeleted?: false } | { time?: number, distance?: number, method?: \"driving\" | \"walking\" | \"cycling\", locationId?: string, isDeleted: true }"
)]
#[allow(dead_code)]
pub struct TravelDataExport;
