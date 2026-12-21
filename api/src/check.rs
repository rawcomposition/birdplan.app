use std::path::Path;

use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::participant::Participant;
use crate::models::trip::load_trip;
use crate::models::user::User;
use crate::storage::Storage;

pub async fn unreadable_rows(pool: &SqlitePool, storage: &Storage) -> AppResult<Vec<String>> {
    let mut failures = Vec::new();
    let trip_ids: Vec<String> = sqlx::query_scalar("SELECT id FROM trips")
        .fetch_all(pool)
        .await?;
    let user_ids: Vec<String> = sqlx::query_scalar("SELECT id FROM users")
        .fetch_all(pool)
        .await?;
    for id in trip_ids {
        if let Err(err) = load_trip(pool, storage, &id).await {
            failures.push(format!("trip {id}: {err}"));
        }
        if let Err(err) = Participant::list_for_trip(pool, &id).await {
            failures.push(format!("participants of trip {id}: {err}"));
        }
    }
    for id in user_ids {
        if let Err(err) = User::find(pool, &id).await {
            failures.push(format!("user {id}: {err}"));
        }
    }
    Ok(failures)
}

pub async fn run(path: &Path, storage: &Storage) -> Result<(), String> {
    let pool = crate::db::open_pool(path)
        .await
        .map_err(|err| format!("Failed to open database: {err}"))?;
    let failures = unreadable_rows(&pool, storage)
        .await
        .map_err(|err| format!("Check failed: {err}"))?;
    pool.close().await;
    for failure in &failures {
        tracing::error!("{failure}");
    }
    if failures.is_empty() {
        tracing::info!("Every trip, participant and user row loads");
        Ok(())
    } else {
        Err(format!("{} row(s) cannot be loaded", failures.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[tokio::test]
    async fn reports_trips_whose_json_does_not_fit() {
        let pool = crate::db::test_pool().await;
        let storage = Storage::from_config(&Config::from_env());
        let insert = "INSERT INTO trips
            (id, owner_id, name, region, bounds_min_x, bounds_max_x, bounds_min_y, bounds_max_y,
            start_month, end_month, itinerary, created_at, updated_at)
            VALUES (?, 'u1', 'Trip', 'US', 0, 1, 0, 1, 1, 2, ?, '2026-01-01T00:00:00.000Z',
            '2026-01-01T00:00:00.000Z')";
        for (id, itinerary) in [
            ("good", r#"[{"id":"d1","locations":[]}]"#),
            (
                "bad",
                r#"[{"id":"d1","locations":[{"type":"hotspot","locationId":"L1"}]}]"#,
            ),
        ] {
            sqlx::query(insert)
                .bind(id)
                .bind(itinerary)
                .execute(&pool)
                .await
                .unwrap();
        }

        let failures = unreadable_rows(&pool, &storage).await.unwrap();
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].starts_with("trip bad:"), "{failures:?}");
    }
}
