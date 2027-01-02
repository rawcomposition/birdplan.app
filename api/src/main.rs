mod auth;
mod avatar;
mod check;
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
mod metrics;
mod models;
mod notify;
mod openbirding;
mod otp;
mod participants;
mod rate_limit;
mod routes;
mod seed_gravatars;
mod session;
mod state;
mod storage;
mod taxonomy;
mod time;
mod turnstile;
mod users;
mod utils;

use std::future::IntoFuture;
use std::io::IsTerminal;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use crate::config::{Config, SHUTDOWN_DRAIN_TIMEOUT};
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
    Check,
}

async fn serve(config: Config) -> Result<(), String> {
    db::migrate(&config.database_path)
        .await
        .map_err(|err| format!("Failed to migrate database: {err}"))?;
    let db = db::open_pool(&config.database_path)
        .await
        .map_err(|err| format!("Failed to open database: {err}"))?;
    db::spawn_cleanup(db.clone());
    metrics::spawn_sampler(db.clone(), &config.database_path);

    if config.cors_origins.is_none() {
        tracing::error!("CORS_ORIGINS is not set");
    }

    let state = Arc::new(AppState {
        storage: Storage::from_config(&config),
        http: http::outbound_client()
            .build()
            .map_err(|err| format!("Failed to build HTTP client: {err}"))?,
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
    tokio::spawn(seed_gravatars::run(state.clone()));
    let (drain_started, draining) = tokio::sync::oneshot::channel::<()>();
    let server = axum::serve(listener, routes::router(state.clone()))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            let _ = drain_started.send(());
        })
        .into_future();
    let drain_deadline = async {
        let _ = draining.await;
        tokio::time::sleep(SHUTDOWN_DRAIN_TIMEOUT).await;
    };
    tokio::select! {
        result = server => result.map_err(|err| err.to_string())?,
        () = drain_deadline => tracing::warn!(
            "Requests still running {}s after the shutdown signal; closing anyway",
            SHUTDOWN_DRAIN_TIMEOUT.as_secs()
        ),
    }
    state.db.close().await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!("Failed to listen for Ctrl-C: {err}");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(err) => {
                tracing::error!("Failed to listen for SIGTERM: {err}");
                std::future::pending::<()>().await;
            }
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
        Command::Check => check::run(&config.database_path, &Storage::from_config(&config)).await,
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("{err}");
            ExitCode::FAILURE
        }
    }
}
