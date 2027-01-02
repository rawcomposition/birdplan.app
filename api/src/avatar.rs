use std::io::Cursor;

use axum::body::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Limits, Rgb, RgbImage};
use reqwest::StatusCode;
use sqlx::SqlitePool;

use crate::config::GRAVATAR_SEED_TIMEOUT;
use crate::error::{AppError, AppResult};
use crate::ids::nano_id;
use crate::models::user::User;
use crate::state::AppState;
use crate::time;
use crate::users::gravatar_hash;

const AVATAR_SIZE: u32 = 256;
const JPEG_QUALITY: u8 = 85;
const MAX_SOURCE_DIMENSION: u32 = 10_000;
const MAX_DECODE_BYTES: u64 = 256 * 1024 * 1024;
const AVATAR_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

pub async fn normalize(bytes: Bytes) -> AppResult<Option<Vec<u8>>> {
    Ok(tokio::task::spawn_blocking(move || to_avatar_jpeg(&bytes).ok()).await?)
}

fn to_avatar_jpeg(bytes: &[u8]) -> ImageResult<Vec<u8>> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_DIMENSION);
    limits.max_image_height = Some(MAX_SOURCE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    limits.reserve(decoder.total_bytes())?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);

    let side = image.width().min(image.height());
    let square = image.crop_imm(
        (image.width() - side) / 2,
        (image.height() - side) / 2,
        side,
        side,
    );
    let mut avatar = flatten_onto_white(square);
    if side > AVATAR_SIZE {
        avatar = imageops::resize(&avatar, AVATAR_SIZE, AVATAR_SIZE, FilterType::Lanczos3);
    }

    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&avatar)?;
    Ok(jpeg)
}

fn flatten_onto_white(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let rgba = image.into_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, alpha] = rgba.get_pixel(x, y).0;
        let alpha = u32::from(alpha);
        Rgb([r, g, b]
            .map(|channel| ((u32::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8))
    })
}

pub async fn store(state: &AppState, jpeg: Vec<u8>) -> AppResult<String> {
    let key = format!("avatars/{}.jpg", nano_id());
    state
        .storage
        .put(
            &state.http,
            &key,
            jpeg,
            "image/jpeg",
            Some(AVATAR_CACHE_CONTROL),
        )
        .await?;
    Ok(key)
}

pub async fn seed_gravatar(state: &AppState, user: &mut User) -> AppResult<()> {
    if user.photo_file.is_some()
        || user.legacy_photo_url.is_some()
        || user.gravatar_checked_at.is_some()
        || !state.storage.accepts_photos()
    {
        return Ok(());
    }
    let Some(hash) = gravatar_hash(&user.email) else {
        return Ok(());
    };
    let url = format!("https://gravatar.com/avatar/{hash}?d=404&s={AVATAR_SIZE}");
    seed_from_url(state, user, &url).await
}

async fn seed_from_url(state: &AppState, user: &mut User, url: &str) -> AppResult<()> {
    if !claim_gravatar_check(&state.db, &user.id).await? {
        return Ok(());
    }
    match copy_and_save(state, &user.id, url).await {
        Ok(photo_file) => {
            user.photo_file = photo_file;
            Ok(())
        }
        Err(err) => {
            release_gravatar_check(&state.db, &user.id).await?;
            Err(err)
        }
    }
}

async fn copy_and_save(state: &AppState, user_id: &str, url: &str) -> AppResult<Option<String>> {
    let copied = tokio::time::timeout(GRAVATAR_SEED_TIMEOUT, copy_gravatar(state, url))
        .await
        .unwrap_or_else(|_| Err(AppError::internal("Timed out")))?;
    let Some(key) = copied else {
        return Ok(None);
    };
    let saved = set_seeded_photo(&state.db, user_id, &key).await;
    if !matches!(saved, Ok(true)) {
        state.storage.delete(&state.http, &key).await;
    }
    if saved? {
        return Ok(Some(key));
    }
    Ok(User::find(&state.db, user_id)
        .await?
        .and_then(|user| user.photo_file))
}

async fn copy_gravatar(state: &AppState, url: &str) -> AppResult<Option<String>> {
    let response = state.http.get(url).send().await?;
    match response.status() {
        StatusCode::OK => {}
        StatusCode::NOT_FOUND => return Ok(None),
        status => return Err(AppError::internal(format!("Gravatar answered {status}"))),
    }
    let Some(jpeg) = normalize(response.bytes().await?).await? else {
        tracing::warn!("Gravatar sent an image that cannot be decoded");
        return Ok(None);
    };
    store(state, jpeg).await.map(Some)
}

async fn claim_gravatar_check(db: &SqlitePool, user_id: &str) -> AppResult<bool> {
    let now = time::now();
    let claimed = sqlx::query!(
        "UPDATE users SET gravatar_checked_at = ?1, updated_at = ?1
        WHERE id = ?2 AND gravatar_checked_at IS NULL AND photo_file IS NULL AND photo_url IS NULL",
        now,
        user_id
    )
    .execute(db)
    .await?;
    Ok(claimed.rows_affected() > 0)
}

async fn release_gravatar_check(db: &SqlitePool, user_id: &str) -> AppResult<()> {
    let now = time::now();
    sqlx::query!(
        "UPDATE users SET gravatar_checked_at = NULL, updated_at = ?
        WHERE id = ? AND photo_file IS NULL",
        now,
        user_id
    )
    .execute(db)
    .await?;
    Ok(())
}

async fn set_seeded_photo(db: &SqlitePool, user_id: &str, key: &str) -> AppResult<bool> {
    let now = time::now();
    let updated = sqlx::query!(
        "UPDATE users SET photo_file = ?, updated_at = ? WHERE id = ? AND photo_file IS NULL",
        key,
        now,
        user_id
    )
    .execute(db)
    .await?;
    Ok(updated.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use image::{ImageFormat, Rgba, RgbaImage};

    use super::*;
    use crate::storage::mock::{MockServer, test_state};
    use crate::users::find_or_create_user_by_email;

    fn encode(image: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.into().write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    fn decode_avatar(bytes: &[u8]) -> RgbImage {
        let jpeg = to_avatar_jpeg(bytes).unwrap();
        assert_eq!(image::guess_format(&jpeg).unwrap(), ImageFormat::Jpeg);
        image::load_from_memory(&jpeg).unwrap().into_rgb8()
    }

    fn assert_close(actual: &Rgb<u8>, expected: [u8; 3]) {
        let close = actual
            .0
            .iter()
            .zip(expected)
            .all(|(a, b)| a.abs_diff(b) <= 6);
        assert!(close, "{actual:?} is not close to {expected:?}");
    }

    #[test]
    fn avatars_are_centre_cropped_squares_of_at_most_256() {
        let wide = RgbImage::from_fn(900, 300, |x, _| {
            if (300..600).contains(&x) {
                Rgb([0, 128, 0])
            } else {
                Rgb([255, 0, 0])
            }
        });
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let avatar = decode_avatar(&encode(wide.clone(), format));
            assert_eq!(avatar.dimensions(), (256, 256), "{format:?}");
            for x in [20, 128, 235] {
                assert_close(avatar.get_pixel(x, 128), [0, 128, 0]);
            }
        }
        let gif = encode(
            RgbaImage::from_pixel(300, 400, Rgba([0, 0, 0, 255])),
            ImageFormat::Gif,
        );
        assert_eq!(decode_avatar(&gif).dimensions(), (256, 256));
    }

    #[test]
    fn small_images_are_not_upscaled() {
        let small = encode(RgbImage::new(40, 60), ImageFormat::Png);
        assert_eq!(decode_avatar(&small).dimensions(), (40, 40));
    }

    #[test]
    fn alpha_is_flattened_onto_white() {
        for (alpha, expected) in [(0, [255; 3]), (128, [127; 3])] {
            let image = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, alpha]));
            let avatar = decode_avatar(&encode(image, ImageFormat::Png));
            assert_close(avatar.get_pixel(32, 32), expected);
        }
    }

    #[test]
    fn exif_orientation_is_applied() {
        let white_left_half = RgbImage::from_fn(64, 64, |x, _| {
            if x < 32 {
                Rgb([255, 255, 255])
            } else {
                Rgb([0, 0, 0])
            }
        });
        let jpeg = encode(white_left_half, ImageFormat::Jpeg);
        let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut rotated = jpeg[..2].to_vec();
        rotated.extend([0xff, 0xe1]);
        rotated.extend((exif.len() as u16 + 2).to_be_bytes());
        rotated.extend(exif);
        rotated.extend(&jpeg[2..]);

        let avatar = decode_avatar(&rotated);
        assert_close(avatar.get_pixel(54, 10), [255, 255, 255]);
        assert_close(avatar.get_pixel(10, 54), [0, 0, 0]);
    }

    #[test]
    fn unreadable_and_oversized_images_are_rejected() {
        let png = encode(RgbImage::new(64, 64), ImageFormat::Png);
        assert!(to_avatar_jpeg(b"").is_err());
        assert!(to_avatar_jpeg(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_err());
        assert!(to_avatar_jpeg(&png[..40]).is_err());
        let too_wide = encode(RgbImage::new(MAX_SOURCE_DIMENSION + 1, 1), ImageFormat::Png);
        assert!(to_avatar_jpeg(&too_wide).is_err());
    }

    async fn new_user(state: &AppState) -> User {
        find_or_create_user_by_email(&state.db, "me@example.com")
            .await
            .unwrap()
            .user
    }

    async fn reload(state: &AppState, user: &User) -> User {
        User::find(&state.db, &user.id).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn gravatar_is_checked_once_and_only_without_a_photo() {
        let state = test_state(None).await;
        let db = &state.db;
        let id = new_user(&state).await.id;
        assert!(claim_gravatar_check(db, &id).await.unwrap());
        assert!(!claim_gravatar_check(db, &id).await.unwrap());
        release_gravatar_check(db, &id).await.unwrap();

        sqlx::query!("UPDATE users SET photo_url = 'https://legacy.example/a.jpg'")
            .execute(db)
            .await
            .unwrap();
        assert!(!claim_gravatar_check(db, &id).await.unwrap());

        sqlx::query!("UPDATE users SET photo_url = NULL, photo_file = 'avatars/a.jpg'")
            .execute(db)
            .await
            .unwrap();
        assert!(!claim_gravatar_check(db, &id).await.unwrap());
        assert!(!set_seeded_photo(db, &id, "avatars/b.jpg").await.unwrap());
    }

    #[tokio::test]
    async fn nothing_is_checked_without_storage() {
        let state = test_state(None).await;
        let mut user = new_user(&state).await;
        seed_gravatar(&state, &mut user).await.unwrap();
        assert_eq!(reload(&state, &user).await.gravatar_checked_at, None);
    }

    #[tokio::test]
    async fn found_gravatar_is_copied_to_storage() {
        let png = encode(RgbImage::new(300, 300), ImageFormat::Png);
        let server = MockServer::start(200, png).await;
        let state = test_state(Some(&server)).await;
        let mut user = new_user(&state).await;
        seed_from_url(&state, &mut user, &server.url("/gravatar"))
            .await
            .unwrap();

        let photo_file = user.photo_file.clone().unwrap();
        let saved = reload(&state, &user).await;
        assert_eq!(saved.photo_file.as_ref(), Some(&photo_file));
        assert!(saved.gravatar_checked_at.is_some());
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1].method, "PUT");
        assert_eq!(requests[1].path, format!("/bucket/{photo_file}"));
    }

    #[tokio::test]
    async fn missing_or_unreadable_gravatar_is_not_checked_again() {
        for (status, body) in [(404, "404 Not Found"), (200, "not an image")] {
            let server = MockServer::start(status, body.into()).await;
            let state = test_state(Some(&server)).await;
            let mut user = new_user(&state).await;
            seed_from_url(&state, &mut user, &server.url("/gravatar"))
                .await
                .unwrap();
            let saved = reload(&state, &user).await;
            assert_eq!(saved.photo_file, None);
            assert!(saved.gravatar_checked_at.is_some());
            assert_eq!(server.requests().len(), 1);
        }
    }

    #[tokio::test]
    async fn failed_gravatar_check_is_retried_later() {
        let server = MockServer::start(503, Vec::new()).await;
        let state = test_state(Some(&server)).await;
        let mut user = new_user(&state).await;
        let seeded = seed_from_url(&state, &mut user, &server.url("/gravatar")).await;
        assert!(seeded.is_err());
        assert_eq!(user.photo_file, None);
        assert_eq!(reload(&state, &user).await.gravatar_checked_at, None);
    }
}
