use std::sync::Arc;

use sqlx::SqlitePool;

use crate::config::Config;
use crate::storage::Storage;

pub struct AppState {
    pub config: Config,
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub storage: Storage,
}

pub type SharedState = Arc<AppState>;
