use std::collections::{HashMap, HashSet};

use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::trip::Hotspot;
use crate::openbirding::lookup_hotspots;
use crate::state::AppState;

pub async fn build_imported_hotspots(
    state: &AppState,
    user_id: &str,
    hotspot_ids: &[String],
    existing_hotspot_ids: &[String],
    include_notes: bool,
) -> AppResult<Vec<Hotspot>> {
    let existing: HashSet<&str> = existing_hotspot_ids.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    let candidate_ids: Vec<String> = hotspot_ids
        .iter()
        .filter(|id| !id.is_empty() && seen.insert(id.as_str()))
        .filter(|id| !existing.contains(id.as_str()))
        .cloned()
        .collect();

    let incoming: Vec<Hotspot> = lookup_hotspots(state, &candidate_ids)
        .await?
        .into_iter()
        .map(|it| Hotspot {
            id: it.id,
            name: it.name,
            original_name: None,
            lat: it.lat,
            lng: it.lng,
            notes: None,
            species: Some(it.num_species.unwrap_or(0.0) as i64),
            checklists: Some(it.num_checklists.unwrap_or(0.0) as i64),
            deleted_at: None,
            favs: Vec::new(),
        })
        .collect();
    if incoming.is_empty() || !include_notes {
        return Ok(incoming);
    }

    let ids: Vec<&str> = incoming.iter().map(|it| it.id.as_str()).collect();
    let ids = crate::db::json_list(&ids);
    let notes_by_id: HashMap<String, String> = sqlx::query!(
        r#"SELECT hotspot_id, notes AS "notes!" FROM saved_hotspots
        WHERE user_id = ? AND hotspot_id IN (SELECT value FROM json_each(?))
            AND notes IS NOT NULL AND notes != ''"#,
        user_id,
        ids
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|row| (row.hotspot_id, row.notes))
    .collect();

    Ok(incoming
        .into_iter()
        .map(|mut it| {
            it.notes = notes_by_id.get(&it.id).cloned();
            it
        })
        .collect())
}

pub async fn list_hotspot_ids(
    db: &SqlitePool,
    user_id: &str,
    list_id: &str,
) -> AppResult<Vec<String>> {
    let ids = sqlx::query_scalar!(
        "SELECT hotspot_id FROM saved_hotspots
        WHERE user_id = ? AND deleted_at IS NULL
            AND EXISTS (SELECT 1 FROM json_each(saved_hotspots.list_ids) WHERE value = ?)
        ORDER BY created_at, rowid",
        user_id,
        list_id
    )
    .fetch_all(db)
    .await?;
    Ok(ids)
}
