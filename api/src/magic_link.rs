use chrono::Duration;
use sqlx::SqlitePool;

use crate::config::MAGIC_LINK_EXPIRATION_DAYS;
use crate::error::{AppError, AppResult};
use crate::ids::{nano_id, nano_id_with_length};
use crate::session::{SessionMeta, create_session, sha256};
use crate::time;

pub struct IssuedMagicLink {
    pub token: String,
    pub expires_at: String,
}

pub struct RedeemedMagicLink {
    pub session_token: String,
    pub user_id: String,
}

pub async fn issue_magic_link(
    db: &SqlitePool,
    user_id: &str,
    created_by_user_id: Option<&str>,
) -> AppResult<IssuedMagicLink> {
    let token = nano_id_with_length(40);
    let expires_at = time::from_now(Duration::days(MAGIC_LINK_EXPIRATION_DAYS));
    let id = nano_id();
    let token_hash = sha256(&token);
    let now = time::now();

    sqlx::query!(
        "INSERT INTO magic_links (id, token_hash, user_id, expires_at, consumed_at, created_by_user_id, created_at, updated_at)
        VALUES (?, ?, ?, ?, NULL, ?, ?, ?)",
        id,
        token_hash,
        user_id,
        expires_at,
        created_by_user_id,
        now,
        now
    )
    .execute(db)
    .await?;

    Ok(IssuedMagicLink { token, expires_at })
}

pub async fn redeem_magic_link(
    db: &SqlitePool,
    token: &str,
    meta: SessionMeta,
) -> AppResult<RedeemedMagicLink> {
    let now = time::now();
    let token_hash = sha256(token);
    let link = sqlx::query!(
        "UPDATE magic_links SET consumed_at = ?1, updated_at = ?1
        WHERE token_hash = ?2 AND consumed_at IS NULL AND expires_at > ?1
        RETURNING id, user_id",
        now,
        token_hash
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::bad_request("This link is invalid or has expired."))?;

    match create_session(db, &link.user_id, meta).await {
        Ok(session) => Ok(RedeemedMagicLink {
            session_token: session.token,
            user_id: link.user_id,
        }),
        Err(err) => {
            let now = time::now();
            sqlx::query!(
                "UPDATE magic_links SET consumed_at = NULL, updated_at = ? WHERE id = ?",
                now,
                link.id
            )
            .execute(db)
            .await?;
            Err(err)
        }
    }
}
