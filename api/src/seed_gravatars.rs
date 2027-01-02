use std::time::Duration;

use reqwest::StatusCode;
use sqlx::SqlitePool;

use crate::avatar::{self, seed_gravatar};
use crate::error::{AppError, AppResult};
use crate::models::user::User;
use crate::state::{AppState, SharedState};
use crate::time;

const PAUSE: Duration = Duration::from_millis(200);

async fn unchecked_user_ids(db: &SqlitePool) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id AS "id!" FROM users
        WHERE photo_file IS NULL AND photo_url IS NULL AND gravatar_checked_at IS NULL
        ORDER BY created_at, rowid"#
    )
    .fetch_all(db)
    .await?)
}

async fn seed_user(state: &AppState, user_id: &str) -> AppResult<bool> {
    let mut user = User::find(&state.db, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User not found"))?;
    seed_gravatar(state, &mut user).await?;
    Ok(user.photo_file.is_some())
}

struct LegacyPhoto {
    user_id: String,
    url: String,
}

async fn legacy_photos(db: &SqlitePool) -> AppResult<Vec<LegacyPhoto>> {
    Ok(sqlx::query_as!(
        LegacyPhoto,
        r#"SELECT id AS "user_id!", photo_url AS "url!" FROM users
        WHERE photo_file IS NULL AND photo_url IS NOT NULL
        ORDER BY created_at, rowid"#
    )
    .fetch_all(db)
    .await?)
}

fn avatar_sized_url(url: &str) -> String {
    match url.rsplit_once("=s") {
        Some((base, size))
            if size
                .strip_suffix("-c")
                .is_some_and(|px| px.parse::<u32>().is_ok()) =>
        {
            format!("{base}=s256-c")
        }
        _ => url.to_string(),
    }
}

async fn copy_legacy_photo(state: &AppState, photo: &LegacyPhoto) -> AppResult<bool> {
    let response = state.http.get(avatar_sized_url(&photo.url)).send().await?;
    if response.status() != StatusCode::OK {
        return Err(AppError::internal(format!(
            "Photo host answered {}",
            response.status()
        )));
    }
    let jpeg = avatar::normalize(response.bytes().await?)
        .await?
        .ok_or_else(|| AppError::internal("The image cannot be decoded"))?;
    let key = avatar::store(state, jpeg).await?;
    let saved = save_legacy_photo(&state.db, photo, &key).await;
    if !matches!(saved, Ok(true)) {
        state.storage.delete(&state.http, &key).await;
    }
    saved
}

async fn save_legacy_photo(db: &SqlitePool, photo: &LegacyPhoto, key: &str) -> AppResult<bool> {
    let now = time::now();
    let updated = sqlx::query!(
        "UPDATE users SET
            photo_file = ?1,
            photo_url = NULL,
            gravatar_checked_at = COALESCE(gravatar_checked_at, ?2),
            updated_at = ?2
        WHERE id = ?3 AND photo_file IS NULL AND photo_url = ?4",
        key,
        now,
        photo.user_id,
        photo.url
    )
    .execute(db)
    .await?;
    Ok(updated.rows_affected() > 0)
}

async fn eligible(db: &SqlitePool) -> AppResult<(Vec<LegacyPhoto>, Vec<String>)> {
    Ok((legacy_photos(db).await?, unchecked_user_ids(db).await?))
}

pub async fn run(state: SharedState) {
    if !state.storage.accepts_photos() {
        return;
    }
    let (legacy, unchecked) = match eligible(&state.db).await {
        Ok(eligible) => eligible,
        Err(err) => {
            tracing::error!("Failed to read users to backfill photos for: {err}");
            return;
        }
    };
    if legacy.is_empty() && unchecked.is_empty() {
        return;
    }

    let (mut legacy_stored, mut legacy_failed) = (0, 0);
    for photo in legacy {
        match copy_legacy_photo(&state, &photo).await {
            Ok(saved) => legacy_stored += i32::from(saved),
            Err(err) => {
                legacy_failed += 1;
                tracing::error!(
                    "Failed to copy legacy photo of user {}: {err}",
                    photo.user_id
                );
            }
        }
        tokio::time::sleep(PAUSE).await;
    }

    let (mut checked, mut stored, mut failed) = (0, 0, 0);
    for user_id in unchecked {
        match seed_user(&state, &user_id).await {
            Ok(has_photo) => {
                checked += 1;
                stored += i32::from(has_photo);
            }
            Err(err) => {
                failed += 1;
                tracing::error!("Failed to copy Gravatar photo of user {user_id}: {err}");
            }
        }
        tokio::time::sleep(PAUSE).await;
    }
    tracing::info!(
        "Photo backfill: legacy {legacy_stored} stored, {legacy_failed} failed; \
        Gravatar {checked} checked, {stored} stored, {failed} failed"
    );
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{ImageFormat, RgbImage};

    use super::*;
    use crate::storage::mock::{MockServer, test_state};

    async fn insert_user(
        db: &SqlitePool,
        id: &str,
        photo_file: Option<&str>,
        photo_url: Option<&str>,
        checked_at: Option<&str>,
    ) {
        sqlx::query!(
            "INSERT INTO users (id, email, photo_file, photo_url, gravatar_checked_at,
                created_at, updated_at)
            VALUES (?1, ?1, ?2, ?3, ?4, '', '')",
            id,
            photo_file,
            photo_url,
            checked_at
        )
        .execute(db)
        .await
        .unwrap();
    }

    async fn copy_from(server: &MockServer) -> (AppResult<bool>, User) {
        let state = test_state(Some(server)).await;
        let url = server.url("/photo=s96-c");
        insert_user(&state.db, "legacy", None, Some(&url), None).await;
        let photo = legacy_photos(&state.db).await.unwrap().pop().unwrap();
        let copied = copy_legacy_photo(&state, &photo).await;
        let user = User::find(&state.db, "legacy").await.unwrap().unwrap();
        (copied, user)
    }

    #[tokio::test]
    async fn each_pass_selects_only_its_own_users() {
        let db = crate::db::test_pool().await;
        for (id, photo_file, photo_url, checked_at) in [
            ("unchecked", None, None, None),
            ("stored", Some("avatars/a.jpg"), None, None),
            ("legacy", None, Some("https://legacy.example/a.jpg"), None),
            ("checked", None, None, Some("2027-01-01T00:00:00.000Z")),
        ] {
            insert_user(&db, id, photo_file, photo_url, checked_at).await;
        }
        assert_eq!(unchecked_user_ids(&db).await.unwrap(), vec!["unchecked"]);
        let legacy = legacy_photos(&db).await.unwrap();
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].user_id, "legacy");
        assert_eq!(legacy[0].url, "https://legacy.example/a.jpg");
    }

    #[test]
    fn google_photos_are_requested_at_avatar_size() {
        for (url, expected) in [
            ("https://g.example/a=s96-c", "https://g.example/a=s256-c"),
            ("https://g.example/a=s96", "https://g.example/a=s96"),
            ("https://g.example/a=s-c", "https://g.example/a=s-c"),
            ("https://g.example/a.jpg", "https://g.example/a.jpg"),
        ] {
            assert_eq!(avatar_sized_url(url), expected);
        }
    }

    #[tokio::test]
    async fn legacy_photo_becomes_a_stored_avatar() {
        let mut png = Cursor::new(Vec::new());
        RgbImage::new(256, 256)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let server = MockServer::start(200, png.into_inner()).await;
        let (copied, user) = copy_from(&server).await;
        assert!(copied.unwrap());
        assert_eq!(user.legacy_photo_url, None);
        assert!(user.gravatar_checked_at.is_some());
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].path, "/photo=s256-c");
        assert_eq!(requests[1].method, "PUT");
        assert_eq!(
            requests[1].path,
            format!("/bucket/{}", user.photo_file.unwrap())
        );
    }

    #[tokio::test]
    async fn failed_legacy_copy_leaves_the_user_untouched() {
        for (status, body) in [(403, ""), (200, "not an image")] {
            let server = MockServer::start(status, body.into()).await;
            let (copied, user) = copy_from(&server).await;
            assert!(copied.is_err());
            assert_eq!(user.photo_file, None);
            assert_eq!(user.legacy_photo_url, Some(server.url("/photo=s96-c")));
            assert_eq!(user.gravatar_checked_at, None);
            assert_eq!(user.updated_at, "");
            assert_eq!(server.requests().len(), 1);
        }
    }

    #[tokio::test]
    async fn legacy_copy_does_not_overwrite_a_changed_photo() {
        let db = crate::db::test_pool().await;
        insert_user(&db, "me", None, Some("https://g.example/new"), None).await;
        let photo = LegacyPhoto {
            user_id: "me".into(),
            url: "https://g.example/old".into(),
        };
        assert!(
            !save_legacy_photo(&db, &photo, "avatars/a.jpg")
                .await
                .unwrap()
        );
    }
}
