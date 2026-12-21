use chrono::Duration;
use rand::RngExt;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::config::{OTP_EXPIRATION_MINUTES, OTP_MAX_ATTEMPTS};
use crate::email::send_otp_email;
use crate::error::{AppError, AppResult};
use crate::ids::nano_id;
use crate::session::{constant_time_eq, sha256};
use crate::state::AppState;
use crate::time;

pub fn generate_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000))
}

pub async fn issue_otp(state: &AppState, email: &str, ip: Option<&str>) -> AppResult<()> {
    let now = time::now();
    let mut tx = crate::db::immediate(&state.db).await?;
    sqlx::query!(
        "UPDATE otp_codes SET consumed_at = ?, updated_at = ? WHERE email = ? AND consumed_at IS NULL",
        now,
        now,
        email
    )
    .execute(&mut *tx)
    .await?;

    let code = generate_code();
    let id = nano_id();
    let code_hash = sha256(&code);
    let expires_at = time::from_now(Duration::minutes(OTP_EXPIRATION_MINUTES));
    sqlx::query!(
        "INSERT INTO otp_codes (id, email, code_hash, expires_at, attempts, consumed_at, ip, created_at, updated_at)
        VALUES (?, ?, ?, ?, 0, NULL, ?, ?, ?)",
        id,
        email,
        code_hash,
        expires_at,
        ip,
        now,
        now
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    send_otp_email(state, email, &code).await
}

pub async fn verify_otp(db: &SqlitePool, email: &str, code: &Value) -> AppResult<()> {
    let now = time::now();
    let invalid = || AppError::bad_request("Invalid or expired code");

    let otp = sqlx::query!(
        "UPDATE otp_codes SET attempts = attempts + 1, updated_at = ?1
        WHERE id = (
            SELECT id FROM otp_codes
            WHERE email = ?2 AND consumed_at IS NULL AND expires_at > ?1 AND attempts < ?3
            ORDER BY created_at DESC LIMIT 1
        )
        RETURNING id, code_hash",
        now,
        email,
        OTP_MAX_ATTEMPTS
    )
    .fetch_optional(db)
    .await?;

    let Some(otp) = otp else {
        let locked = sqlx::query_scalar!(
            r#"SELECT 1 AS "found!: i64" FROM otp_codes
            WHERE email = ? AND consumed_at IS NULL AND expires_at > ? AND attempts >= ? LIMIT 1"#,
            email,
            now,
            OTP_MAX_ATTEMPTS
        )
        .fetch_optional(db)
        .await?;
        if locked.is_some() {
            return Err(AppError::bad_request(
                "Too many attempts. Please request a new code.",
            ));
        }
        return Err(invalid());
    };

    let Value::String(code) = code else {
        return Err(AppError::internal(
            "TypeError: The \"data\" argument must be of type string",
        ));
    };
    if !constant_time_eq(&sha256(code), &otp.code_hash) {
        return Err(invalid());
    }

    let consumed = sqlx::query!(
        "UPDATE otp_codes SET consumed_at = ?, updated_at = ? WHERE id = ? AND consumed_at IS NULL",
        now,
        now,
        otp.id
    )
    .execute(db)
    .await?;
    if consumed.rows_affected() == 0 {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_six_digits() {
        for _ in 0..100 {
            let code = generate_code();
            assert_eq!(code.len(), 6);
            assert!(code.bytes().all(|b| b.is_ascii_digit()));
        }
    }

    #[tokio::test]
    async fn verify_counts_attempts_and_consumes() {
        let db = crate::db::test_pool().await;
        let now = time::now();
        let expires = time::from_now(Duration::minutes(10));
        let hash = sha256("123456");
        sqlx::query!(
            "INSERT INTO otp_codes (id, email, code_hash, expires_at, created_at, updated_at)
            VALUES ('o1', 'a@b.co', ?, ?, ?, ?)",
            hash,
            expires,
            now,
            now
        )
        .execute(&db)
        .await
        .unwrap();

        let code = |code: &str| Value::String(code.into());
        assert!(verify_otp(&db, "a@b.co", &code("000000")).await.is_err());
        assert!(
            verify_otp(&db, "a@b.co", &serde_json::json!(123456))
                .await
                .is_err()
        );
        verify_otp(&db, "a@b.co", &code("123456")).await.unwrap();
        assert!(verify_otp(&db, "a@b.co", &code("123456")).await.is_err());
        let attempts = sqlx::query_scalar!("SELECT attempts FROM otp_codes WHERE id = 'o1'")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(attempts, 3);
    }
}
