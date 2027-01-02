use std::time::Duration;

use reqwest::header::{CACHE_CONTROL, CONTENT_TYPE};
use rusty_s3::actions::{DeleteObject, PutObject, S3Action};
use rusty_s3::{Bucket, Credentials, UrlStyle};

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::ids::nano_id;

const PRESIGN_DURATION: Duration = Duration::from_secs(60);

pub struct Storage {
    public_url: Option<String>,
    bucket: Option<(Bucket, Credentials)>,
    is_dev: bool,
}

impl Storage {
    pub fn from_config(config: &Config) -> Self {
        let bucket = config.s3.as_ref().and_then(|s3| {
            let endpoint = url::Url::parse(&s3.endpoint)
                .ok()
                .and_then(|url| url::Url::parse(&url.origin().ascii_serialization()).ok())?;
            match Bucket::new(endpoint, UrlStyle::Path, s3.bucket.clone(), "auto") {
                Ok(bucket) => Some((bucket, Credentials::new(&s3.key_id, &s3.secret))),
                Err(err) => {
                    tracing::error!("Invalid S3 configuration: {err}");
                    None
                }
            }
        });
        Self {
            public_url: config.s3_public_url.clone().filter(|url| !url.is_empty()),
            bucket,
            is_dev: config.is_dev,
        }
    }

    pub fn image_url(&self, file_name: Option<&str>) -> Option<String> {
        let file_name = file_name.filter(|name| !name.is_empty())?;
        let public_url = self.public_url.as_deref()?;
        Some(format!("{public_url}/{file_name}"))
    }

    pub fn photo_url(
        &self,
        photo_file: Option<&str>,
        legacy_photo_url: Option<&str>,
    ) -> Option<String> {
        self.image_url(photo_file)
            .or_else(|| legacy_photo_url.map(str::to_string))
    }

    pub fn accepts_photos(&self) -> bool {
        self.bucket.is_some() && self.public_url.is_some()
    }

    pub async fn put(
        &self,
        http: &reqwest::Client,
        key: &str,
        bytes: impl Into<reqwest::Body>,
        content_type: &str,
        cache_control: Option<&str>,
    ) -> AppResult<()> {
        let Some((bucket, credentials)) = &self.bucket else {
            return Err(AppError::internal("S3 storage not configured"));
        };

        let signed = PutObject::new(bucket, Some(credentials), key).sign(PRESIGN_DURATION);
        let mut request = http
            .put(signed)
            .header(CONTENT_TYPE, content_type)
            .body(bytes);
        if let Some(cache_control) = cache_control {
            request = request.header(CACHE_CONTROL, cache_control);
        }
        let upload = request.send().await?;
        if !upload.status().is_success() {
            let status = upload.status();
            let detail = upload.text().await.unwrap_or_default();
            return Err(AppError::internal(format!(
                "Failed to upload image to storage: {status} {detail}"
            )));
        }
        Ok(())
    }

    pub async fn delete(&self, http: &reqwest::Client, key: &str) {
        if self.is_dev {
            return;
        }
        let Some((bucket, credentials)) = &self.bucket else {
            return;
        };

        let signed = DeleteObject::new(bucket, Some(credentials), key).sign(PRESIGN_DURATION);
        match http.delete(signed).send().await {
            Ok(response) if response.status().is_success() => {}
            Ok(response) => {
                tracing::error!("Failed to delete {key} from storage: {}", response.status());
            }
            Err(err) => {
                tracing::error!("Failed to delete {key} from storage: {}", err.without_url());
            }
        }
    }

    pub async fn upload_mapbox_image(
        &self,
        http: &reqwest::Client,
        mapbox_image_url: &str,
    ) -> AppResult<Option<String>> {
        if self.bucket.is_none() {
            tracing::warn!("S3 storage not configured, skipping image upload");
            return Ok(None);
        }

        let response = http.get(mapbox_image_url).send().await?;
        if !response.status().is_success() {
            tracing::error!("Failed to load Mapbox image {}", response.status());
            return Ok(None);
        }
        let bytes = response.bytes().await?;
        let file_name = format!("{}.png", nano_id());

        self.put(http, &file_name, bytes, "image/png", None).await?;

        Ok(Some(file_name))
    }
}

#[cfg(test)]
pub mod mock {
    use std::sync::{Arc, Mutex};

    use axum::body::Bytes;
    use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
    use axum::{Router, serve};

    use super::Storage;
    use crate::config::{Config, S3Config};
    use crate::state::{AppState, SharedState};

    pub const PUBLIC_URL: &str = "https://images.example.com";

    #[derive(Clone)]
    pub struct MockRequest {
        pub method: Method,
        pub path: String,
        pub content_type: Option<String>,
        pub cache_control: Option<String>,
        pub body: Bytes,
    }

    pub struct MockServer {
        origin: String,
        requests: Arc<Mutex<Vec<MockRequest>>>,
    }

    impl MockServer {
        pub async fn start(get_status: u16, get_body: Vec<u8>) -> Self {
            let requests = Arc::new(Mutex::new(Vec::new()));
            let recorded = requests.clone();
            let handler = move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| {
                let text = |name| {
                    headers
                        .get(name)
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_string)
                };
                let response = match method {
                    Method::GET => (StatusCode::from_u16(get_status).unwrap(), get_body.clone()),
                    _ => (StatusCode::OK, Vec::new()),
                };
                recorded.lock().unwrap().push(MockRequest {
                    method,
                    path: uri.path().to_string(),
                    content_type: text(header::CONTENT_TYPE),
                    cache_control: text(header::CACHE_CONTROL),
                    body,
                });
                async move { response }
            };
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let origin = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(serve(listener, Router::new().fallback(handler)).into_future());
            Self { origin, requests }
        }

        pub fn url(&self, path: &str) -> String {
            format!("{}{path}", self.origin)
        }

        pub fn requests(&self) -> Vec<MockRequest> {
            self.requests.lock().unwrap().clone()
        }
    }

    pub async fn test_state(server: Option<&MockServer>) -> SharedState {
        let config = Config {
            s3: server.map(|server| S3Config {
                key_id: "key".into(),
                secret: "secret".into(),
                endpoint: server.origin.clone(),
                bucket: "bucket".into(),
            }),
            s3_public_url: Some(PUBLIC_URL.into()),
            is_dev: false,
            ..Config::from_env()
        };
        Arc::new(AppState {
            storage: Storage::from_config(&config),
            http: reqwest::Client::new(),
            db: crate::db::test_pool().await,
            config,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Storage;
    use super::mock::{MockServer, PUBLIC_URL, test_state};
    use crate::config::Config;

    #[tokio::test]
    async fn put_and_delete_reach_the_object() {
        let server = MockServer::start(200, Vec::new()).await;
        let state = test_state(Some(&server)).await;
        let (storage, http) = (&state.storage, &state.http);
        storage
            .put(http, "avatars/a.jpg", "jpeg", "image/jpeg", Some("public"))
            .await
            .unwrap();
        storage
            .put(http, "b.png", "png", "image/png", None)
            .await
            .unwrap();
        storage.delete(http, "avatars/a.jpg").await;

        let requests = server.requests();
        assert_eq!(requests[0].method, "PUT");
        assert_eq!(requests[0].path, "/bucket/avatars/a.jpg");
        assert_eq!(requests[0].content_type.as_deref(), Some("image/jpeg"));
        assert_eq!(requests[0].cache_control.as_deref(), Some("public"));
        assert_eq!(requests[0].body, "jpeg");
        assert_eq!(requests[1].path, "/bucket/b.png");
        assert_eq!(requests[1].cache_control, None);
        assert_eq!(requests[2].method, "DELETE");
        assert_eq!(requests[2].path, "/bucket/avatars/a.jpg");
    }

    #[tokio::test]
    async fn dev_never_deletes() {
        let server = MockServer::start(200, Vec::new()).await;
        let state = test_state(Some(&server)).await;
        let storage = Storage::from_config(&Config {
            is_dev: true,
            ..state.config.clone()
        });
        storage.delete(&state.http, "avatars/a.jpg").await;
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn photo_url_prefers_the_stored_file() {
        let storage = &test_state(None).await.storage;
        let legacy = Some("https://legacy.example/a.jpg");
        assert_eq!(
            storage.photo_url(Some("avatars/a.jpg"), legacy),
            Some(format!("{PUBLIC_URL}/avatars/a.jpg"))
        );
        assert_eq!(storage.photo_url(None, legacy).as_deref(), legacy);
        assert_eq!(storage.photo_url(None, None), None);
    }
}
