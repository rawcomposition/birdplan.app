use serde_json::Value;
use sqlx::SqlitePool;
use sqlx::types::Json;

use crate::ids::nano_id;
use crate::time;

#[derive(Debug, Default)]
pub struct LogInput<'a> {
    pub kind: &'a str,
    pub email: Option<&'a str>,
    pub user_id: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub data: Option<Value>,
}

pub async fn log_event(db: &SqlitePool, input: LogInput<'_>) {
    let id = nano_id();
    let now = time::now();
    let data = input.data.map(Json);
    let result = sqlx::query!(
        "INSERT INTO logs (id, type, email, user_id, ip, data, created_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        id,
        input.kind,
        input.email,
        input.user_id,
        input.ip,
        data,
        now,
        now
    )
    .execute(db)
    .await;
    if let Err(err) = result {
        tracing::error!("[log] failed to write {}: {err}", input.kind);
    }
}
