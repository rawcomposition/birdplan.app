use serde::{Deserialize, Serialize};
use sqlx::SqliteExecutor;
use sqlx::types::Json;
use ts_rs::TS;

use crate::error::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "TEXT", rename_all = "lowercase")]
#[ts(export)]
pub enum ParticipantStatus {
    Pending,
    Active,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "TEXT", rename_all = "lowercase")]
#[ts(export)]
pub enum ParticipantListMode {
    World,
    Custom,
}

#[derive(Debug, Clone)]
pub struct Participant {
    pub id: String,
    pub trip_id: String,
    pub status: ParticipantStatus,
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub name: Option<String>,
    pub list_mode: ParticipantListMode,
    pub lifelist: Vec<String>,
    pub lifelist_updated_at: Option<String>,
    pub is_owner: bool,
    pub invite_expires_at: Option<String>,
}

struct ParticipantRow {
    id: String,
    trip_id: String,
    status: ParticipantStatus,
    user_id: Option<String>,
    email: Option<String>,
    name: Option<String>,
    list_mode: ParticipantListMode,
    lifelist: Json<Vec<String>>,
    lifelist_updated_at: Option<String>,
    is_owner: bool,
    invite_expires_at: Option<String>,
}

impl From<ParticipantRow> for Participant {
    fn from(row: ParticipantRow) -> Self {
        Self {
            id: row.id,
            trip_id: row.trip_id,
            status: row.status,
            user_id: row.user_id,
            email: row.email,
            name: row.name,
            list_mode: row.list_mode,
            lifelist: row.lifelist.0,
            lifelist_updated_at: row.lifelist_updated_at,
            is_owner: row.is_owner,
            invite_expires_at: row.invite_expires_at,
        }
    }
}

impl Participant {
    pub async fn find(
        db: impl SqliteExecutor<'_>,
        id: &str,
        trip_id: &str,
    ) -> AppResult<Option<Self>> {
        let row = sqlx::query_as!(
            ParticipantRow,
            r#"SELECT id, trip_id, status AS "status: ParticipantStatus", user_id, email, name,
                list_mode AS "list_mode: ParticipantListMode",
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at, is_owner,
                invite_expires_at
            FROM participants WHERE id = ? AND trip_id = ?"#,
            id,
            trip_id
        )
        .fetch_optional(db)
        .await?;
        Ok(row.map(Participant::from))
    }

    pub async fn find_by_invite_token(
        db: impl SqliteExecutor<'_>,
        token: &str,
    ) -> AppResult<Option<Self>> {
        let row = sqlx::query_as!(
            ParticipantRow,
            r#"SELECT id, trip_id, status AS "status: ParticipantStatus", user_id, email, name,
                list_mode AS "list_mode: ParticipantListMode",
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at, is_owner,
                invite_expires_at
            FROM participants WHERE invite_token = ?"#,
            token
        )
        .fetch_optional(db)
        .await?;
        Ok(row.map(Participant::from))
    }

    pub async fn list_for_trip(db: impl SqliteExecutor<'_>, trip_id: &str) -> AppResult<Vec<Self>> {
        let rows = sqlx::query_as!(
            ParticipantRow,
            r#"SELECT id, trip_id, status AS "status: ParticipantStatus", user_id, email, name,
                list_mode AS "list_mode: ParticipantListMode",
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at, is_owner,
                invite_expires_at
            FROM participants WHERE trip_id = ? ORDER BY created_at, rowid"#,
            trip_id
        )
        .fetch_all(db)
        .await?;
        Ok(rows.into_iter().map(Participant::from).collect())
    }

    pub async fn list_active_for_trip(
        db: impl SqliteExecutor<'_>,
        trip_id: &str,
    ) -> AppResult<Vec<Self>> {
        let rows = sqlx::query_as!(
            ParticipantRow,
            r#"SELECT id, trip_id, status AS "status: ParticipantStatus", user_id, email, name,
                list_mode AS "list_mode: ParticipantListMode",
                lifelist AS "lifelist: Json<Vec<String>>", lifelist_updated_at, is_owner,
                invite_expires_at
            FROM participants WHERE trip_id = ? AND status = 'active' ORDER BY created_at, rowid"#,
            trip_id
        )
        .fetch_all(db)
        .await?;
        Ok(rows.into_iter().map(Participant::from).collect())
    }
}
