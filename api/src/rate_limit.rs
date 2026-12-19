use sqlx::SqlitePool;

use crate::config::RateRule;
use crate::error::AppResult;
use crate::time;

async fn hit_rule(
    db: &SqlitePool,
    action: &str,
    scope_type: &str,
    scope_value: &str,
    rule: RateRule,
) -> AppResult<bool> {
    let window_start_ms = time::now_ms().div_euclid(rule.window_ms) * rule.window_ms;
    let window_start_at = time::from_ms(window_start_ms);
    let expires_at = time::from_ms(window_start_ms + rule.window_ms);

    let count = sqlx::query_scalar!(
        "INSERT INTO rate_limits (action, scope_type, scope_value, window_ms, window_start_at, count, expires_at)
        VALUES (?, ?, ?, ?, ?, 1, ?)
        ON CONFLICT (action, scope_type, scope_value, window_ms, window_start_at)
        DO UPDATE SET count = count + 1
        RETURNING count",
        action,
        scope_type,
        scope_value,
        rule.window_ms,
        window_start_at,
        expires_at
    )
    .fetch_one(db)
    .await?;

    Ok(count <= rule.limit)
}

pub async fn enforce_rate_limit(
    db: &SqlitePool,
    action: &str,
    scope_type: &str,
    scope_value: &str,
    rules: &[RateRule],
) -> AppResult<bool> {
    for rule in rules {
        if !hit_rule(db, action, scope_type, scope_value, *rule).await? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::rate_limits;

    #[tokio::test]
    async fn counts_hits_within_a_window() {
        let db = crate::db::test_pool().await;
        let rules = rate_limits::REQUEST_CODE_EMAIL;
        let hit = || enforce_rate_limit(&db, "request_code", "email", "a@b.co", rules);
        assert!(hit().await.unwrap());
        assert!(hit().await.unwrap());
        assert!(!hit().await.unwrap());
        assert!(
            enforce_rate_limit(&db, "request_code", "email", "other@b.co", rules)
                .await
                .unwrap()
        );
    }
}
