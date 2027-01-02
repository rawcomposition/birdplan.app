use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::StatusCode;
use axum::routing::{delete, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use ts_rs::TS;

use crate::auth::Auth;
use crate::avatar;
use crate::config::rate_limits;
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, JsonBody, empty};
use crate::js::truthy;
use crate::models::user::{User, UserResponse};
use crate::otp::{issue_otp, verify_otp};
use crate::rate_limit::enforce_rate_limit;
use crate::session::invalidate_other_sessions;
use crate::state::SharedState;
use crate::time;
use crate::users::{is_valid_email, normalize_email};

const MAX_PHOTO_BYTES: usize = 5 * 1024 * 1024;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/", delete(delete_account))
        .route("/photo", put(upload_photo).delete(remove_photo))
        .route("/request-email-change", post(request_email_change))
        .route("/update-email", post(update_email))
}

fn email_in_use() -> AppError {
    AppError::bad_request("That email is already in use")
}

async fn email_taken_by_other(state: &SharedState, email: &str, user_id: &str) -> AppResult<bool> {
    let existing = sqlx::query_scalar!("SELECT id FROM users WHERE email = ?", email)
        .fetch_optional(&state.db)
        .await?;
    Ok(existing.is_some_and(|id| id != user_id))
}

async fn delete_account(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<Value>> {
    let user_id = session.user_id;

    let mut tx = crate::db::immediate(&state.db).await?;
    let user = sqlx::query!("SELECT email, photo_file FROM users WHERE id = ?", user_id)
        .fetch_optional(&mut *tx)
        .await?;
    let (email, photo_file) = user.map(|user| (user.email, user.photo_file)).unzip();
    sqlx::query!("DELETE FROM participants WHERE user_id = ?", user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM trips WHERE owner_id = ?", user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM users WHERE id = ?", user_id)
        .execute(&mut *tx)
        .await?;
    if let Some(email) = email.filter(|email| !email.is_empty()) {
        sqlx::query!("DELETE FROM otp_codes WHERE email = ?", email)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    if let Some(photo_file) = photo_file.flatten() {
        state.storage.delete(&state.http, &photo_file).await;
    }

    Ok(empty())
}

async fn replace_photo(
    state: &SharedState,
    user_id: &str,
    photo_file: Option<&str>,
) -> AppResult<UserResponse> {
    let now = time::now();
    let mut tx = crate::db::immediate(&state.db).await?;
    let previous = User::find(&mut *tx, user_id)
        .await?
        .ok_or_else(AppError::unauthorized)?
        .photo_file;
    sqlx::query!(
        "UPDATE users SET
            photo_file = ?1,
            photo_url = NULL,
            gravatar_checked_at = COALESCE(gravatar_checked_at, ?2),
            updated_at = ?2
        WHERE id = ?3",
        photo_file,
        now,
        user_id
    )
    .execute(&mut *tx)
    .await?;
    let user = User::find(&mut *tx, user_id)
        .await?
        .ok_or_else(AppError::unauthorized)?;
    tx.commit().await?;

    if let Some(previous) = previous {
        state.storage.delete(&state.http, &previous).await;
    }

    Ok(user.into_response(&state.storage))
}

async fn upload_photo(
    State(state): State<SharedState>,
    Auth(session): Auth,
    body: Result<Bytes, BytesRejection>,
) -> AppResult<Json<UserResponse>> {
    let too_large = || AppError::bad_request("Photo must be 5 MB or smaller");
    let bytes = body.map_err(|err| match err.status() {
        StatusCode::PAYLOAD_TOO_LARGE => too_large(),
        status => AppError::new(status, err.body_text()),
    })?;
    if bytes.is_empty() {
        return Err(AppError::bad_request("A photo is required"));
    }
    if bytes.len() > MAX_PHOTO_BYTES {
        return Err(too_large());
    }
    if !state.storage.accepts_photos() {
        return Err(AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Photo uploads are not available right now",
        ));
    }

    let allowed = enforce_rate_limit(
        &state.db,
        "upload_photo",
        "user",
        &session.user_id,
        rate_limits::UPLOAD_PHOTO_USER,
    )
    .await?;
    if !allowed {
        return Err(AppError::too_many_requests());
    }

    let jpeg = avatar::normalize(bytes)
        .await?
        .ok_or_else(|| AppError::bad_request("That file is not a supported image"))?;
    let photo_file = avatar::store(&state, jpeg).await?;
    let replaced = replace_photo(&state, &session.user_id, Some(&photo_file)).await;
    if replaced.is_err() {
        state.storage.delete(&state.http, &photo_file).await;
    }
    replaced.map(Json)
}

async fn remove_photo(
    State(state): State<SharedState>,
    Auth(session): Auth,
) -> AppResult<Json<UserResponse>> {
    replace_photo(&state, &session.user_id, None)
        .await
        .map(Json)
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RequestEmailChangeInput {
    #[ts(optional)]
    pub email: Option<String>,
}

async fn request_email_change(
    State(state): State<SharedState>,
    Auth(session): Auth,
    ClientIp(ip): ClientIp,
    JsonBody(input): JsonBody<RequestEmailChangeInput>,
) -> AppResult<Json<Value>> {
    let email = normalize_email(input.email.as_deref());
    if email.is_empty() || !is_valid_email(&email) {
        return Err(AppError::bad_request("A valid email is required"));
    }

    let email_ok = enforce_rate_limit(
        &state.db,
        "request_code",
        "email",
        &email,
        rate_limits::REQUEST_CODE_EMAIL,
    )
    .await?;
    let ip_ok = enforce_rate_limit(
        &state.db,
        "request_code",
        "ip",
        &ip,
        rate_limits::REQUEST_CODE_IP,
    )
    .await?;
    let user_ok = enforce_rate_limit(
        &state.db,
        "request_code",
        "userId",
        &session.user_id,
        rate_limits::REQUEST_CODE_IP,
    )
    .await?;
    if !email_ok || !ip_ok || !user_ok {
        return Err(AppError::too_many_requests());
    }

    if email_taken_by_other(&state, &email, &session.user_id).await? {
        return Err(email_in_use());
    }

    issue_otp(&state, &email, Some(&ip)).await?;

    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateEmailInput {
    #[ts(optional)]
    pub email: Option<String>,
    #[ts(optional, as = "Option<String>")]
    pub code: Option<Value>,
}

async fn update_email(
    State(state): State<SharedState>,
    Auth(session): Auth,
    ClientIp(ip): ClientIp,
    JsonBody(input): JsonBody<UpdateEmailInput>,
) -> AppResult<Json<Value>> {
    let email = normalize_email(input.email.as_deref());
    if email.is_empty() || !truthy(input.code.as_ref()) {
        return Err(AppError::bad_request("Email and code are required"));
    }

    let email_ok = enforce_rate_limit(
        &state.db,
        "verify_code",
        "email",
        &email,
        rate_limits::VERIFY_CODE_EMAIL,
    )
    .await?;
    let ip_ok = enforce_rate_limit(
        &state.db,
        "verify_code",
        "ip",
        &ip,
        rate_limits::VERIFY_CODE_IP,
    )
    .await?;
    if !email_ok || !ip_ok {
        return Err(AppError::too_many_requests());
    }

    if email_taken_by_other(&state, &email, &session.user_id).await? {
        return Err(email_in_use());
    }

    verify_otp(
        &state.db,
        &email,
        input.code.as_ref().unwrap_or(&Value::Null),
    )
    .await?;

    let now = time::now();
    let updated = sqlx::query!(
        "UPDATE users SET email = ?, updated_at = ? WHERE id = ?",
        email,
        now,
        session.user_id
    )
    .execute(&state.db)
    .await;
    match updated {
        Err(err) if crate::db::is_unique_violation(&err) => return Err(email_in_use()),
        result => {
            result?;
        }
    }

    invalidate_other_sessions(&state.db, &session.user_id, &session.id).await?;

    Ok(Json(json!({ "message": "Email updated successfully" })))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{ImageFormat, RgbImage};
    use reqwest::Method;

    use super::*;
    use crate::session::{SessionMeta, create_session};
    use crate::storage::mock::{MockServer, PUBLIC_URL, test_state};
    use crate::users::find_or_create_user_by_email;

    struct Api {
        state: SharedState,
        origin: String,
        token: String,
        user_id: String,
    }

    impl Api {
        async fn start(storage: Option<&MockServer>) -> Self {
            let state = test_state(storage).await;
            let user_id = find_or_create_user_by_email(&state.db, "me@example.com")
                .await
                .unwrap()
                .user
                .id;
            let meta = SessionMeta {
                user_agent: None,
                ip: None,
            };
            let token = create_session(&state.db, &user_id, meta)
                .await
                .unwrap()
                .token;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let origin = format!("http://{}", listener.local_addr().unwrap());
            let router = crate::routes::router(state.clone());
            tokio::spawn(axum::serve(listener, router).into_future());
            Self {
                state,
                origin,
                token,
                user_id,
            }
        }

        async fn send(&self, method: Method, path: &str, body: Vec<u8>) -> (u16, Value) {
            let response = self
                .state
                .http
                .request(method, format!("{}/v1{path}", self.origin))
                .bearer_auth(&self.token)
                .body(body)
                .send()
                .await
                .unwrap();
            let status = response.status().as_u16();
            (status, response.json().await.unwrap())
        }

        async fn upload(&self, body: Vec<u8>) -> (u16, Value) {
            self.send(Method::PUT, "/account/photo", body).await
        }

        async fn remove(&self) -> (u16, Value) {
            self.send(Method::DELETE, "/account/photo", Vec::new())
                .await
        }

        async fn user(&self) -> User {
            User::find(&self.state.db, &self.user_id)
                .await
                .unwrap()
                .unwrap()
        }

        async fn set_legacy_photo(&self) {
            sqlx::query!("UPDATE users SET photo_url = 'https://legacy.example/a.jpg'")
                .execute(&self.state.db)
                .await
                .unwrap();
        }
    }

    fn png() -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::new(300, 300)
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[tokio::test]
    async fn upload_replaces_the_previous_photo() {
        let server = MockServer::start(200, Vec::new()).await;
        let api = Api::start(Some(&server)).await;
        api.set_legacy_photo().await;

        let (status, body) = api.upload(png()).await;
        assert_eq!(status, 200, "{body}");
        let first = api.user().await;
        let first_file = first.photo_file.unwrap();
        assert_eq!(body["_id"], json!(api.user_id));
        assert_eq!(
            body["photoUrl"],
            json!(format!("{PUBLIC_URL}/{first_file}"))
        );
        assert!(body.get("photoFile").is_none());
        assert!(body.get("gravatarCheckedAt").is_none());
        assert_eq!(first.legacy_photo_url, None);
        assert!(first.gravatar_checked_at.is_some());

        assert_eq!(api.upload(png()).await.0, 200);
        let second_file = api.user().await.photo_file.unwrap();
        assert_ne!(first_file, second_file);

        let requests: Vec<(String, String)> = server
            .requests()
            .into_iter()
            .map(|request| (request.method.to_string(), request.path))
            .collect();
        let expected = [
            ("PUT", &first_file),
            ("PUT", &second_file),
            ("DELETE", &first_file),
        ]
        .map(|(method, file)| (method.to_string(), format!("/bucket/{file}")));
        assert_eq!(requests, expected);
        let stored = &server.requests()[0];
        assert_eq!(stored.content_type.as_deref(), Some("image/jpeg"));
        assert_eq!(
            stored.cache_control.as_deref(),
            Some("public, max-age=31536000, immutable")
        );
    }

    #[tokio::test]
    async fn unusable_uploads_are_rejected() {
        let server = MockServer::start(200, Vec::new()).await;
        let api = Api::start(Some(&server)).await;
        for (body, message) in [
            (Vec::new(), "A photo is required"),
            (
                vec![0; MAX_PHOTO_BYTES + 1],
                "Photo must be 5 MB or smaller",
            ),
            (
                b"not an image".to_vec(),
                "That file is not a supported image",
            ),
        ] {
            let response = api.upload(body).await;
            assert_eq!(response, (400, json!({ "message": message })));
        }
        assert!(server.requests().is_empty());
        assert_eq!(api.user().await.photo_file, None);
    }

    #[tokio::test]
    async fn uploads_are_rate_limited_per_user() {
        let server = MockServer::start(200, Vec::new()).await;
        let api = Api::start(Some(&server)).await;
        for _ in 0..rate_limits::UPLOAD_PHOTO_USER[0].limit {
            assert_eq!(api.upload(b"x".to_vec()).await.0, 400);
        }
        assert_eq!(api.upload(b"x".to_vec()).await.0, 429);
    }

    #[tokio::test]
    async fn photo_routes_need_a_session_and_storage() {
        let mut api = Api::start(None).await;
        assert_eq!(
            api.upload(png()).await,
            (
                503,
                json!({ "message": "Photo uploads are not available right now" })
            )
        );
        api.token = String::new();
        assert_eq!(api.upload(Vec::new()).await.0, 401);
        assert_eq!(api.remove().await.0, 401);
    }

    #[tokio::test]
    async fn remove_clears_every_photo_and_stops_gravatar() {
        let server = MockServer::start(200, Vec::new()).await;
        let api = Api::start(Some(&server)).await;
        api.set_legacy_photo().await;

        let (status, body) = api.remove().await;
        assert_eq!(status, 200);
        assert!(body.get("photoUrl").is_none());
        let removed = api.user().await;
        assert_eq!(removed.legacy_photo_url, None);
        assert!(removed.gravatar_checked_at.is_some());
        assert!(server.requests().is_empty());

        api.upload(png()).await;
        let photo_file = api.user().await.photo_file.unwrap();
        assert_eq!(api.remove().await.0, 200);
        assert_eq!(api.user().await.photo_file, None);
        let last = server.requests().pop().unwrap();
        assert_eq!(last.method, "DELETE");
        assert_eq!(last.path, format!("/bucket/{photo_file}"));
    }

    #[tokio::test]
    async fn deleting_the_account_deletes_the_photo() {
        let server = MockServer::start(200, Vec::new()).await;
        let api = Api::start(Some(&server)).await;
        api.upload(png()).await;
        let photo_file = api.user().await.photo_file.unwrap();

        let response = api.send(Method::DELETE, "/account", Vec::new()).await;
        assert_eq!(response, (200, json!({})));
        let last = server.requests().pop().unwrap();
        assert_eq!(last.method, "DELETE");
        assert_eq!(last.path, format!("/bucket/{photo_file}"));
    }
}
