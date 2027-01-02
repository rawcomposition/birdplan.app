use std::collections::HashMap;

use serde::Serialize;
use sqlx::SqliteExecutor;
use sqlx::types::Json;
use ts_rs::TS;

use crate::error::AppResult;
use crate::storage::Storage;

#[derive(Debug, Clone)]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub email: String,
    pub photo_file: Option<String>,
    pub legacy_photo_url: Option<String>,
    pub gravatar_checked_at: Option<String>,
    pub lifelist: Vec<String>,
    pub lifelist_updated_at: Option<String>,
    pub exceptions: Vec<String>,
    pub dismissed_notice_id: Option<String>,
    pub last_active_at: Option<String>,
    pub last_authenticated_at: Option<String>,
    pub is_admin: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "User")]
pub struct UserResponse {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub photo_url: Option<String>,
    pub lifelist: Vec<String>,
    pub lifelist_updated_at: Option<String>,
    pub exceptions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dismissed_notice_id: Option<String>,
    pub last_active_at: Option<String>,
    pub last_authenticated_at: Option<String>,
    pub is_admin: bool,
    pub created_at: String,
    pub updated_at: String,
}

struct UserRow {
    id: String,
    name: Option<String>,
    email: String,
    photo_file: Option<String>,
    photo_url: Option<String>,
    gravatar_checked_at: Option<String>,
    lifelist: Json<Vec<String>>,
    lifelist_updated_at: Option<String>,
    exceptions: Json<Vec<String>>,
    dismissed_notice_id: Option<String>,
    last_active_at: Option<String>,
    last_authenticated_at: Option<String>,
    is_admin: bool,
    created_at: String,
    updated_at: String,
}

impl From<UserRow> for User {
    fn from(row: UserRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            email: row.email,
            photo_file: row.photo_file,
            legacy_photo_url: row.photo_url,
            gravatar_checked_at: row.gravatar_checked_at,
            lifelist: row.lifelist.0,
            lifelist_updated_at: row.lifelist_updated_at,
            exceptions: row.exceptions.0,
            dismissed_notice_id: row.dismissed_notice_id,
            last_active_at: row.last_active_at,
            last_authenticated_at: row.last_authenticated_at,
            is_admin: row.is_admin,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

impl User {
    pub fn photo_url(&self, storage: &Storage) -> Option<String> {
        storage.photo_url(self.photo_file.as_deref(), self.legacy_photo_url.as_deref())
    }

    pub fn into_response(self, storage: &Storage) -> UserResponse {
        UserResponse {
            photo_url: self.photo_url(storage),
            id: self.id,
            name: self.name,
            email: self.email,
            lifelist: self.lifelist,
            lifelist_updated_at: self.lifelist_updated_at,
            exceptions: self.exceptions,
            dismissed_notice_id: self.dismissed_notice_id,
            last_active_at: self.last_active_at,
            last_authenticated_at: self.last_authenticated_at,
            is_admin: self.is_admin,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }

    pub async fn find(db: impl SqliteExecutor<'_>, id: &str) -> AppResult<Option<Self>> {
        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, name, email, photo_file, photo_url, gravatar_checked_at,
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at,
                exceptions AS "exceptions: Json<Vec<String>>",
                dismissed_notice_id, last_active_at, last_authenticated_at, is_admin,
                created_at, updated_at
            FROM users WHERE id = ?"#,
            id
        )
        .fetch_optional(db)
        .await?;
        Ok(row.map(User::from))
    }

    pub async fn find_by_email(
        db: impl SqliteExecutor<'_>,
        email: &str,
    ) -> AppResult<Option<Self>> {
        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, name, email, photo_file, photo_url, gravatar_checked_at,
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at,
                exceptions AS "exceptions: Json<Vec<String>>",
                dismissed_notice_id, last_active_at, last_authenticated_at, is_admin,
                created_at, updated_at
            FROM users WHERE email = ?"#,
            email
        )
        .fetch_optional(db)
        .await?;
        Ok(row.map(User::from))
    }

    pub async fn find_many(
        db: impl SqliteExecutor<'_>,
        ids: &[String],
    ) -> AppResult<HashMap<String, Self>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let ids = crate::db::json_list(ids);
        let rows = sqlx::query_as!(
            UserRow,
            r#"SELECT id AS "id!", name, email, photo_file, photo_url, gravatar_checked_at,
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at,
                exceptions AS "exceptions: Json<Vec<String>>",
                dismissed_notice_id, last_active_at, last_authenticated_at, is_admin,
                created_at, updated_at
            FROM users WHERE id IN (SELECT value FROM json_each(?))"#,
            ids
        )
        .fetch_all(db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.id.clone(), User::from(row)))
            .collect())
    }
}
