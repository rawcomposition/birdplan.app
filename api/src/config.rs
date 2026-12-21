use std::path::PathBuf;
use std::time::Duration;

pub const SHARE_CODE_TTL_MINUTES: i64 = 10;
pub const OTP_EXPIRATION_MINUTES: i64 = 10;
pub const OTP_MAX_ATTEMPTS: i64 = 5;
pub const INVITE_EXPIRATION_DAYS: i64 = 7;
pub const MAGIC_LINK_EXPIRATION_DAYS: i64 = 7;
pub const SESSION_INACTIVITY_DAYS: i64 = 365;
pub const OUTBOUND_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const OUTBOUND_TIMEOUT: Duration = Duration::from_secs(20);
pub const SHUTDOWN_DRAIN_TIMEOUT: Duration = Duration::from_secs(25);

const DEFAULT_PORT: u16 = 5100;
const DEFAULT_DATABASE_PATH: &str = "data/birdplan.db";

#[derive(Debug, Clone, Copy)]
pub struct RateRule {
    pub limit: i64,
    pub window_ms: i64,
}

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;

const fn rule(limit: i64, window_ms: i64) -> RateRule {
    RateRule { limit, window_ms }
}

pub mod rate_limits {
    use super::{HOUR, MINUTE, RateRule, SECOND, rule};

    pub const REQUEST_CODE_EMAIL: &[RateRule] = &[rule(2, 30 * SECOND), rule(5, HOUR)];
    pub const REQUEST_CODE_IP: &[RateRule] = &[rule(10, HOUR)];
    pub const VERIFY_CODE_EMAIL: &[RateRule] = &[rule(10, 10 * MINUTE)];
    pub const VERIFY_CODE_IP: &[RateRule] = &[rule(20, 10 * MINUTE)];
    pub const OTP_NOT_RECEIVED_EMAIL: &[RateRule] = &[rule(1, 10 * MINUTE)];
    pub const OTP_NOT_RECEIVED_IP: &[RateRule] = &[rule(10, HOUR)];
    pub const REDEEM_MAGIC_LINK_IP: &[RateRule] = &[rule(20, 10 * MINUTE)];
    pub const INVITE_USER: &[RateRule] = &[rule(30, HOUR), rule(60, 24 * HOUR)];
}

#[derive(Clone)]
pub struct S3Config {
    pub key_id: String,
    pub secret: String,
    pub endpoint: String,
    pub bucket: String,
}

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub database_path: PathBuf,
    pub is_dev: bool,
    pub cors_origins: Option<Vec<String>>,
    pub frontend_url: String,
    pub resend_api_key: String,
    pub mapbox_server_key: String,
    pub deepl_key: String,
    pub ebird_api_key: String,
    pub openbirding_api_url: Option<String>,
    pub ntfy_topic: Option<String>,
    pub turnstile_secret_key: Option<String>,
    pub s3: Option<S3Config>,
    pub s3_public_url: Option<String>,
}

fn non_empty_env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

fn env_or_empty(key: &str) -> String {
    non_empty_env(key).unwrap_or_default()
}

impl Config {
    pub fn from_env() -> Self {
        let s3 = match (
            non_empty_env("S3_KEY_ID"),
            non_empty_env("S3_SECRET"),
            non_empty_env("S3_ENDPOINT"),
            non_empty_env("S3_BUCKET"),
        ) {
            (Some(key_id), Some(secret), Some(endpoint), Some(bucket)) => Some(S3Config {
                key_id,
                secret,
                endpoint,
                bucket,
            }),
            _ => None,
        };

        Self {
            port: non_empty_env("PORT")
                .and_then(|p| p.parse().ok())
                .unwrap_or(DEFAULT_PORT),
            database_path: PathBuf::from(
                non_empty_env("DATABASE_PATH").unwrap_or_else(|| DEFAULT_DATABASE_PATH.into()),
            ),
            is_dev: std::env::var("NODE_ENV").as_deref() != Ok("production"),
            cors_origins: non_empty_env("CORS_ORIGINS")
                .map(|origins| origins.split(',').map(str::to_string).collect()),
            frontend_url: env_or_empty("FRONTEND_URL"),
            resend_api_key: env_or_empty("RESEND_API_KEY"),
            mapbox_server_key: env_or_empty("MAPBOX_SERVER_KEY"),
            deepl_key: env_or_empty("DEEPL_KEY"),
            ebird_api_key: env_or_empty("EBIRD_API_KEY"),
            openbirding_api_url: non_empty_env("OPENBIRDING_API_URL"),
            ntfy_topic: non_empty_env("NTFY_TOPIC"),
            turnstile_secret_key: non_empty_env("TURNSTILE_SECRET_KEY"),
            s3,
            s3_public_url: non_empty_env("S3_PUBLIC_URL")
                .map(|url| url.trim_end_matches('/').to_string()),
        }
    }
}
