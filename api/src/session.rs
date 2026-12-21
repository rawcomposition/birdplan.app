use chrono::Duration;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;

use crate::config::SESSION_INACTIVITY_DAYS;
use crate::error::AppResult;
use crate::ids::secure_random_string;
use crate::time;

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub secret_hash: String,
    pub user_id: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct SessionMeta {
    pub user_agent: Option<String>,
    pub ip: Option<String>,
}

pub struct NewSession {
    pub token: String,
}

pub fn sha256(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

pub fn session_expiry() -> String {
    time::from_now(Duration::days(SESSION_INACTIVITY_DAYS))
}

pub async fn create_session(
    db: &SqlitePool,
    user_id: &str,
    meta: SessionMeta,
) -> AppResult<NewSession> {
    let id = secure_random_string();
    let secret = secure_random_string();
    let secret_hash = sha256(&secret);
    let now = time::now();
    let expires_at = session_expiry();

    sqlx::query!(
        "INSERT INTO sessions
            (id, secret_hash, user_id, last_active_at, expires_at, user_agent, ip, created_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        id,
        secret_hash,
        user_id,
        now,
        expires_at,
        meta.user_agent,
        meta.ip,
        now,
        now
    )
    .execute(db)
    .await?;

    sqlx::query!(
        "UPDATE users SET last_authenticated_at = ?, updated_at = ? WHERE id = ?",
        now,
        now,
        user_id
    )
    .execute(db)
    .await?;

    Ok(NewSession {
        token: format!("{id}.{secret}"),
    })
}

pub async fn validate_session_token(db: &SqlitePool, token: &str) -> AppResult<Option<Session>> {
    let parts: Vec<&str> = token.split('.').collect();
    let [id, secret] = parts.as_slice() else {
        return Ok(None);
    };
    if id.is_empty() || secret.is_empty() {
        return Ok(None);
    }

    let Some(session) = sqlx::query_as!(
        Session,
        "SELECT id, secret_hash, user_id, expires_at FROM sessions WHERE id = ?",
        id
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(None);
    };

    let expired = time::to_ms(&session.expires_at).is_none_or(|ms| ms <= time::now_ms());
    if expired {
        invalidate_session(db, id).await?;
        return Ok(None);
    }

    if !constant_time_eq(&sha256(secret), &session.secret_hash) {
        return Ok(None);
    }

    Ok(Some(session))
}

pub async fn invalidate_session(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query!("DELETE FROM sessions WHERE id = ?", id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn invalidate_other_sessions(
    db: &SqlitePool,
    user_id: &str,
    except_session_id: &str,
) -> AppResult<()> {
    sqlx::query!(
        "DELETE FROM sessions WHERE user_id = ? AND id != ?",
        user_id,
        except_session_id
    )
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_like_node_crypto() {
        assert_eq!(
            sha256("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "abcd"));
    }

    async fn insert_user(db: &SqlitePool, id: &str) {
        let now = time::now();
        sqlx::query!(
            "INSERT INTO users (id, email, created_at, updated_at) VALUES (?, ?, ?, ?)",
            id,
            "a@example.com",
            now,
            now
        )
        .execute(db)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn session_tokens_round_trip() {
        let db = crate::db::test_pool().await;
        insert_user(&db, "user1").await;
        let created = create_session(&db, "user1", SessionMeta::default())
            .await
            .unwrap();
        let session = validate_session_token(&db, &created.token)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(session.user_id, "user1");
        let id = created.token.split('.').next().unwrap();
        assert_eq!(session.id, id);

        let wrong = format!("{id}.nope");
        assert!(validate_session_token(&db, &wrong).await.unwrap().is_none());
        assert!(
            validate_session_token(&db, "a.b.c")
                .await
                .unwrap()
                .is_none()
        );

        let past = "2000-01-01T00:00:00.000Z";
        sqlx::query!("UPDATE sessions SET expires_at = ?", past)
            .execute(&db)
            .await
            .unwrap();
        assert!(
            validate_session_token(&db, &created.token)
                .await
                .unwrap()
                .is_none()
        );
        let remaining = sqlx::query_scalar!("SELECT COUNT(*) FROM sessions")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(remaining, 0);
    }
}
