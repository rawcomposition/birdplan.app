use std::sync::LazyLock;

use regex::Regex;
use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::ids::nano_id;
use crate::models::user::User;
use crate::session::sha256;
use crate::time;

pub const DEFAULT_LIST_NAME: &str = "Favorites";

static EMAIL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\s\x{feff}@]+@[^\s\x{feff}@]+\.[^\s\x{feff}@]+$").unwrap());

pub fn normalize_email(email: Option<&str>) -> String {
    email
        .map(|e| crate::js::trim(e).to_lowercase())
        .unwrap_or_default()
}

pub fn gravatar_hash(email: &str) -> Option<String> {
    Some(normalize_email(Some(email)))
        .filter(|email| !email.is_empty())
        .map(|email| sha256(&email))
}

pub fn is_valid_email(email: &str) -> bool {
    EMAIL_RE.is_match(email)
}

pub struct FoundUser {
    pub user: User,
    pub is_new_user: bool,
}

pub async fn insert_user(conn: &mut sqlx::SqliteConnection, email: &str) -> AppResult<String> {
    let id = nano_id();
    let email = email.to_lowercase();
    let now = time::now();
    sqlx::query!(
        "INSERT INTO users (id, email, last_active_at, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        id,
        email,
        now,
        now,
        now
    )
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

pub async fn find_or_create_user_by_email(db: &SqlitePool, email: &str) -> AppResult<FoundUser> {
    if let Some(user) = User::find_by_email(db, email).await? {
        return Ok(FoundUser {
            user,
            is_new_user: false,
        });
    }

    let mut tx = crate::db::immediate(db).await?;
    if let Some(user) = User::find_by_email(&mut *tx, email).await? {
        return Ok(FoundUser {
            user,
            is_new_user: false,
        });
    }
    let user_id = insert_user(&mut tx, email).await?;
    let list_id = nano_id();
    let now = time::now();
    sqlx::query!(
        "INSERT INTO hotspot_lists (id, user_id, name, created_at) VALUES (?, ?, ?, ?)",
        list_id,
        user_id,
        DEFAULT_LIST_NAME,
        now
    )
    .execute(&mut *tx)
    .await?;
    let user = User::find(&mut *tx, &user_id)
        .await?
        .ok_or_else(|| crate::error::AppError::internal("Failed to create account"))?;
    tx.commit().await?;

    Ok(FoundUser {
        user,
        is_new_user: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_normalize_and_validate_like_node() {
        assert_eq!(normalize_email(Some("  A@B.Co ")), "a@b.co");
        assert_eq!(normalize_email(None), "");
        assert!(is_valid_email("a@b.co"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("a b@c.de"));
    }

    #[test]
    fn gravatar_hash_matches_frontend_normalization() {
        assert_eq!(
            gravatar_hash("  Jane.Doe@Example.COM ").as_deref(),
            Some("86e0b9e56c17cc4d12387e1949b85053fbe73bc3ce5a1188713a9d300cc6133d")
        );
        assert_eq!(gravatar_hash("  "), None);
    }

    #[tokio::test]
    async fn creates_user_with_default_list_once() {
        let db = crate::db::test_pool().await;
        let first = find_or_create_user_by_email(&db, "new@example.com")
            .await
            .unwrap();
        assert!(first.is_new_user);
        let second = find_or_create_user_by_email(&db, "new@example.com")
            .await
            .unwrap();
        assert!(!second.is_new_user);
        assert_eq!(first.user.id, second.user.id);
        let lists = sqlx::query_scalar!(
            "SELECT name FROM hotspot_lists WHERE user_id = ?",
            first.user.id
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(lists, vec![DEFAULT_LIST_NAME.to_string()]);
    }
}
