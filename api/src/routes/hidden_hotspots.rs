use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde_json::Value;

use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::http::empty;
use crate::ids::nano_id;
use crate::state::SharedState;
use crate::time;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", get(list))
        .route("/{hotspot_id}", put(hide).delete(unhide))
}

fn hotspot_id(raw: &str) -> AppResult<&str> {
    let hotspot_id = crate::js::trim(raw);
    if hotspot_id.is_empty() {
        return Err(AppError::bad_request("Hotspot ID is required"));
    }
    Ok(hotspot_id)
}

async fn list(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<Vec<String>>> {
    let ids = sqlx::query_scalar!(
        "SELECT hotspot_id FROM hidden_hotspots WHERE user_id = ? ORDER BY created_at, rowid",
        session.user_id
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(ids))
}

async fn hide(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(raw_hotspot_id): Path<String>,
) -> AppResult<Json<Value>> {
    let hotspot_id = hotspot_id(&raw_hotspot_id)?;
    let id = nano_id();
    let now = time::now();

    let mut tx = crate::db::immediate(&state.db).await?;
    sqlx::query!(
        "INSERT INTO hidden_hotspots (id, user_id, hotspot_id, created_at) VALUES (?, ?, ?, ?)
        ON CONFLICT (user_id, hotspot_id) DO NOTHING",
        id,
        session.user_id,
        hotspot_id,
        now
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE saved_hotspots SET list_ids = '[]', updated_at = ?
        WHERE user_id = ? AND hotspot_id = ? AND notes IS NOT NULL AND notes != ''",
        now,
        session.user_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM saved_hotspots
        WHERE user_id = ? AND hotspot_id = ? AND (notes IS NULL OR notes = '')",
        session.user_id,
        hotspot_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(empty())
}

async fn unhide(
    State(state): State<SharedState>,
    Auth(session): Auth,
    Path(raw_hotspot_id): Path<String>,
) -> AppResult<Json<Value>> {
    let hotspot_id = hotspot_id(&raw_hotspot_id)?;
    sqlx::query!(
        "DELETE FROM hidden_hotspots WHERE user_id = ? AND hotspot_id = ?",
        session.user_id,
        hotspot_id
    )
    .execute(&state.db)
    .await?;
    Ok(empty())
}
