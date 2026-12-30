use axum::extract::State;
use axum::routing::{patch, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::auth::Auth;
use crate::db;
use crate::error::{AppError, AppResult};
use crate::http::{JsonBody, empty};
use crate::js;
use crate::state::SharedState;
use crate::taxonomy::sci_names_to_codes;
use crate::time;

const MAX_NAME_LENGTH: usize = 80;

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
    if name
        .as_ref()
        .is_some_and(|name| name.encode_utf16().count() > MAX_NAME_LENGTH)
    {
        return Err(AppError::bad_request("Name is too long"));
    }
    let exceptions = keep(input.exceptions)
        .map(|value| js::cast_string_array(&value))
        .transpose()?
        .map(SqlJson);
    let dismissed_notice_id = js::cast_string(keep(input.dismissed_notice_id).as_ref())?;

    let now = time::now();
    let mut tx = db::immediate(&state.db).await?;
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
    .execute(&mut *tx)
    .await?;

    if let Some(name) = name {
        sqlx::query!(
            "UPDATE participants SET name = ?, updated_at = ? WHERE user_id = ?",
            name,
            now,
            session.user_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::extract::Path;
    use axum::http::StatusCode;
    use serde_json::json;

    use super::*;
    use crate::config::Config;
    use crate::routes::participants::invite_info;
    use crate::session::Session;
    use crate::state::AppState;
    use crate::storage::Storage;
    use crate::users::find_or_create_user_by_email;

    async fn test_state() -> SharedState {
        let config = Config::from_env();
        Arc::new(AppState {
            storage: Storage::from_config(&config),
            http: reqwest::Client::new(),
            db: db::test_pool().await,
            config,
        })
    }

    async fn insert_user(state: &SharedState, email: &str) -> String {
        find_or_create_user_by_email(&state.db, email)
            .await
            .unwrap()
            .user
            .id
    }

    async fn insert_trip(state: &SharedState, id: &str, owner_id: &str) {
        let now = time::now();
        sqlx::query!(
            "INSERT INTO trips (id, owner_id, name, region, bounds_min_x, bounds_max_x,
                bounds_min_y, bounds_max_y, start_month, end_month, created_at, updated_at)
            VALUES (?1, ?2, 'Trip', 'US', 0, 0, 0, 0, 1, 1, ?3, ?3)",
            id,
            owner_id,
            now
        )
        .execute(&state.db)
        .await
        .unwrap();
    }

    async fn insert_participant(state: &SharedState, trip_id: &str, user_id: &str) {
        let id = format!("{trip_id}-{user_id}");
        let now = time::now();
        sqlx::query!(
            "INSERT INTO participants (id, trip_id, user_id, name, created_at, updated_at)
            VALUES (?1, ?2, ?3, 'Old', ?4, ?4)",
            id,
            trip_id,
            user_id,
            now
        )
        .execute(&state.db)
        .await
        .unwrap();
    }

    async fn insert_invite(state: &SharedState, trip_id: &str) {
        let now = time::now();
        sqlx::query!(
            "INSERT INTO participants (id, trip_id, status, invite_token, created_at, updated_at)
            VALUES (?1, ?1, 'pending', ?1, ?2, ?2)",
            trip_id,
            now
        )
        .execute(&state.db)
        .await
        .unwrap();
    }

    async fn inviter_name(state: &SharedState, token: &str) -> Option<String> {
        let Json(invite) = invite_info(State(state.clone()), Path(token.into()))
            .await
            .unwrap();
        invite.inviter_name
    }

    async fn rename(state: &SharedState, user_id: &str, name: &str) -> AppResult<()> {
        let session = Session {
            id: "session".into(),
            secret_hash: String::new(),
            user_id: user_id.into(),
            expires_at: String::new(),
        };
        update_profile(
            State(state.clone()),
            Auth(session),
            JsonBody(json!({ "name": name })),
        )
        .await
        .map(|_| ())
    }

    async fn user_name(state: &SharedState, user_id: &str) -> Option<String> {
        sqlx::query_scalar!("SELECT name FROM users WHERE id = ?", user_id)
            .fetch_one(&state.db)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn rename_updates_invites_and_own_participants_only() {
        let state = test_state().await;
        let me = insert_user(&state, "me@example.com").await;
        let other = insert_user(&state, "other@example.com").await;
        insert_trip(&state, "mine", &me).await;
        insert_trip(&state, "theirs", &other).await;
        for trip_id in ["mine", "theirs"] {
            insert_participant(&state, trip_id, &me).await;
            insert_participant(&state, trip_id, &other).await;
            insert_invite(&state, trip_id).await;
        }

        rename(&state, &me, "  New  ").await.unwrap();

        assert_eq!(inviter_name(&state, "mine").await.as_deref(), Some("New"));
        assert_eq!(inviter_name(&state, "theirs").await, None);

        assert_eq!(user_name(&state, &me).await.as_deref(), Some("New"));
        assert_eq!(user_name(&state, &other).await, None);

        let participants =
            sqlx::query!("SELECT user_id, name FROM participants WHERE user_id IS NOT NULL")
                .fetch_all(&state.db)
                .await
                .unwrap();
        assert_eq!(participants.len(), 4);
        for participant in participants {
            let is_me = participant.user_id.as_deref() == Some(me.as_str());
            let expected = if is_me { "New" } else { "Old" };
            assert_eq!(participant.name.as_deref(), Some(expected));
        }
    }

    #[tokio::test]
    async fn name_is_capped() {
        let state = test_state().await;
        let me = insert_user(&state, "me@example.com").await;
        let longest = "a".repeat(MAX_NAME_LENGTH);

        rename(&state, &me, &longest).await.unwrap();
        let err = rename(&state, &me, &format!("{longest}a"))
            .await
            .unwrap_err();

        assert!(matches!(
            err,
            AppError::Http { status: StatusCode::BAD_REQUEST, ref message } if message == "Name is too long"
        ));
        assert_eq!(user_name(&state, &me).await, Some(longest));
    }
}
