use std::time::Duration;

use rusty_s3::actions::{PutObject, S3Action};
use rusty_s3::{Bucket, Credentials, UrlStyle};

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::ids::nano_id;

const PRESIGN_DURATION: Duration = Duration::from_secs(60);

pub struct Storage {
    public_url: Option<String>,
    bucket: Option<(Bucket, Credentials)>,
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
        }
    }

    pub fn image_url(&self, file_name: Option<&str>) -> Option<String> {
        let file_name = file_name.filter(|name| !name.is_empty())?;
        let public_url = self.public_url.as_deref()?;
        Some(format!("{public_url}/{file_name}"))
    }

    pub async fn upload_mapbox_image(
        &self,
        http: &reqwest::Client,
        mapbox_image_url: &str,
    ) -> AppResult<Option<String>> {
        let Some((bucket, credentials)) = &self.bucket else {
            tracing::warn!("S3 storage not configured, skipping image upload");
            return Ok(None);
        };

        let response = http.get(mapbox_image_url).send().await?;
        if !response.status().is_success() {
            tracing::error!("Failed to load Mapbox image {}", response.status());
            return Ok(None);
        }
        let bytes = response.bytes().await?;
        let file_name = format!("{}.png", nano_id());

        let signed = PutObject::new(bucket, Some(credentials), &file_name).sign(PRESIGN_DURATION);
        let upload = http
            .put(signed)
            .header(reqwest::header::CONTENT_TYPE, "image/png")
            .body(bytes)
            .send()
            .await?;
        if !upload.status().is_success() {
            let status = upload.status();
            let detail = upload.text().await.unwrap_or_default();
            return Err(AppError::internal(format!(
                "Failed to upload image to storage: {status} {detail}"
            )));
        }

        Ok(Some(file_name))
    }
}
