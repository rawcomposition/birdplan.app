use axum::extract::{Path, State};
use axum::routing::patch;
use axum::{Json, Router};
use indexmap::IndexMap;
use serde_json::Value;
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::error::AppResult;
use crate::http::{JsonBody, empty};
use crate::js::{self, cast_string, field};
use crate::models::trip::touch_trip;
use crate::participants::ensure_trip_editor;
use crate::state::SharedState;
use crate::time;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/add-star", patch(add_star))
        .route("/remove-star", patch(remove_star))
        .route("/set-notes", patch(set_notes))
}

#[derive(TS)]
#[ts(export)]
#[allow(dead_code)]
pub struct TargetStarInput {
    code: String,
}

#[derive(TS)]
#[ts(export)]
#[allow(dead_code)]
pub struct TargetNotesInput {
    code: String,
    notes: String,
}

async fn add_star(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let code = cast_string(field(&data, "code")?)?;

    let now = time::now();
    sqlx::query!(
        "UPDATE trips SET
            target_stars = CASE
                WHEN ?1 IS NULL OR EXISTS (SELECT 1 FROM json_each(target_stars) WHERE value = ?1)
                    THEN target_stars
                ELSE json_insert(target_stars, '$[#]', ?1)
            END,
            updated_at = ?2
        WHERE id = ?3",
        code,
        now,
        trip_id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}

async fn remove_star(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let code = cast_string(field(&data, "code")?)?;

    let now = time::now();
    sqlx::query!(
        "UPDATE trips SET
            target_stars = CASE
                WHEN ?1 IS NULL THEN target_stars
                ELSE (SELECT json_group_array(value ORDER BY key) FROM json_each(target_stars) WHERE value != ?1)
            END,
            updated_at = ?2
        WHERE id = ?3",
        code,
        now,
        trip_id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}

async fn set_notes(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(trip_id): Path<String>,
    JsonBody(data): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    ensure_trip_editor(&state.db, &trip_id, &session.user_id).await?;
    let code = js::to_string(field(&data, "code")?);
    let notes = field(&data, "notes")?;
    if notes.is_none() {
        touch_trip(&state.db, &trip_id).await?;
        return Ok(empty());
    }
    let notes = cast_string(notes)?;

    let mut tx = crate::db::immediate(&state.db).await?;
    let Some(SqlJson(mut target_notes)) = sqlx::query_scalar!(
        r#"SELECT target_notes AS "target_notes: SqlJson<IndexMap<String, String>>"
        FROM trips WHERE id = ?"#,
        trip_id
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(empty());
    };
    match notes {
        Some(notes) => {
            target_notes.insert(code, notes);
        }
        None => {
            target_notes.shift_remove(&code);
        }
    }
    let target_notes = SqlJson(target_notes);
    let now = time::now();
    sqlx::query!(
        "UPDATE trips SET target_notes = ?, updated_at = ? WHERE id = ?",
        target_notes,
        now,
        trip_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(empty())
}
