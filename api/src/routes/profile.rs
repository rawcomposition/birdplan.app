use axum::extract::State;
use axum::routing::{patch, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::js;
use crate::state::SharedState;
use crate::taxonomy::sci_names_to_codes;
use crate::time;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", patch(update_profile))
        .route("/lifelist", put(import_lifelist))
        .route("/lifelist/add", post(add_to_lifelist))
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateProfileInput {
    #[ts(optional, as = "Option<String>")]
    pub name: Option<Value>,
    #[ts(optional, as = "Option<Vec<String>>")]
    pub exceptions: Option<Value>,
    #[ts(optional, as = "Option<String>")]
    pub dismissed_notice_id: Option<Value>,
}

async fn update_profile(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(body): JsonBody<Value>,
) -> AppResult<Json<Value>> {
    if !body.is_object() {
        return Err(AppError::internal(format!(
            "Profile update body must be an object, got {body}"
        )));
    }
    let input: UpdateProfileInput = serde_json::from_value(body)?;
    let keep = |value: Option<Value>| value.filter(|value| js::truthy(Some(value)));
    let name = match keep(input.name) {
        Some(Value::String(name)) => Some(js::trim(&name).to_string()).filter(|n| !n.is_empty()),
        other => js::cast_string(other.as_ref())?,
    };
    let exceptions = keep(input.exceptions)
        .map(|value| js::cast_string_array(&value))
        .transpose()?
        .map(SqlJson);
    let dismissed_notice_id = js::cast_string(keep(input.dismissed_notice_id).as_ref())?;

    let now = time::now();
    sqlx::query!(
        "UPDATE users SET
            name = COALESCE(?1, name),
            exceptions = COALESCE(?2, exceptions),
            dismissed_notice_id = COALESCE(?3, dismissed_notice_id),
            updated_at = ?4
        WHERE id = ?5",
        name,
        exceptions,
        dismissed_notice_id,
        now,
        session.user_id
    )
    .execute(&state.db)
    .await?;

    if let Some(name) = name {
        sqlx::query!(
            "UPDATE participants SET name = ?, updated_at = ? WHERE user_id = ?",
            name,
            now,
            session.user_id
        )
        .execute(&state.db)
        .await?;
    }

    Ok(empty())
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LifelistImportInput {
    #[ts(type = "string[]")]
    pub sci_names: Option<Value>,
}

async fn import_lifelist(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(input): JsonBody<LifelistImportInput>,
) -> AppResult<Json<Value>> {
    let Some(Value::Array(sci_names)) = input.sci_names else {
        return Err(AppError::bad_request("Missing sciNames"));
    };
    let sci_names: Vec<String> = sci_names
        .into_iter()
        .filter_map(|name| match name {
            Value::String(name) => Some(name),
            _ => None,
        })
        .collect();

    let codes = SqlJson(sci_names_to_codes(&state, &sci_names).await?);

    let now = time::now();
    sqlx::query!(
        "UPDATE users SET lifelist = ?1, lifelist_updated_at = ?2, updated_at = ?2 WHERE id = ?3",
        codes,
        now,
        session.user_id
    )
    .execute(&state.db)
    .await?;

    Ok(empty())
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AddToLifelistInput {
    #[ts(type = "string")]
    pub code: Option<Value>,
}

async fn add_to_lifelist(
    State(state): State<SharedState>,
    Auth(session): Auth,
    JsonBody(input): JsonBody<AddToLifelistInput>,
) -> AppResult<Json<Value>> {
    let code = input.code.filter(|code| js::truthy(Some(code)));
    let Some(code) = js::cast_string(code.as_ref())? else {
        return Err(AppError::bad_request("Missing code"));
    };

    let now = time::now();
    sqlx::query!(
        "UPDATE users SET
            lifelist = CASE WHEN EXISTS (SELECT 1 FROM json_each(lifelist) WHERE value = ?1)
                THEN lifelist ELSE json_insert(lifelist, '$[#]', ?1) END,
            exceptions = (SELECT json_group_array(value ORDER BY key) FROM json_each(exceptions) WHERE value != ?1),
            lifelist_updated_at = ?2,
            updated_at = ?2
        WHERE id = ?3",
        code,
        now,
        session.user_id
    )
    .execute(&state.db)
    .await?;

    Ok(empty())
}
