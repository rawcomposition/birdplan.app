mod auth;
mod config;
mod db;
mod email;
mod error;
mod hotspot_import;
mod http;
mod ids;
mod itinerary;
mod js;
mod json;
mod kml;
mod log;
mod magic_link;
mod mapbox;
mod models;
mod notify;
mod openbirding;
mod otp;
mod participants;
mod rate_limit;
mod routes;
mod session;
mod state;
mod storage;
mod taxonomy;
mod time;
mod turnstile;
mod users;
mod utils;

use std::io::IsTerminal;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::state::AppState;
use crate::storage::Storage;

#[derive(Parser)]
#[command(name = "birdplan-api", about = "BirdPlan API server")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Serve,
    Migrate,
}

async fn serve(config: Config) -> Result<(), String> {
    db::migrate(&config.database_path)
        .await
        .map_err(|err| format!("Failed to migrate database: {err}"))?;
    let db = db::open_pool(&config.database_path)
        .await
        .map_err(|err| format!("Failed to open database: {err}"))?;
    db::spawn_cleanup(db.clone());

    if config.cors_origins.is_none() {
        tracing::error!("CORS_ORIGINS is not set");
    }

    let state = Arc::new(AppState {
        storage: Storage::from_config(&config),
        http: reqwest::Client::new(),
        db,
        config,
    });

    let address = std::net::SocketAddr::from(([0, 0, 0, 0], state.config.port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|err| err.to_string())?;
    tracing::info!(
        "Server is running on http://localhost:{}",
        state.config.port
    );
    axum::serve(listener, routes::router(state.clone()))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|err| err.to_string())?;
    state.db.close().await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let dotenv = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();
    if let Err(err) = dotenv
        && !err.not_found()
    {
        tracing::error!("Failed to load .env: {err}");
    }

    let config = Config::from_env();
    let result = match Cli::parse().command.unwrap_or(Command::Serve) {
        Command::Serve => serve(config).await,
        Command::Migrate => db::migrate(&config.database_path)
            .await
            .map_err(|err| format!("Failed to migrate database: {err}")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("{err}");
            ExitCode::FAILURE
        }
    }
}
