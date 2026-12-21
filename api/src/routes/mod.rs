mod account;
mod admin;
mod auth;
mod contact;
mod ebird_proxy;
mod hidden_hotspots;
mod hotspot_lists;
mod hotspots;
mod participants;
mod profile;
mod region;
mod saved_hotspots;
mod taxonomy;
mod trips;

use axum::extract::DefaultBodyLimit;
use axum::routing::get;
use axum::{Router, middleware};
use tower_http::trace::TraceLayer;

use crate::http::{cors, method_not_allowed_as_not_found, not_found, run_to_completion};
use crate::state::SharedState;

const BODY_LIMIT_BYTES: usize = 20 * 1024 * 1024;

pub fn router(state: SharedState) -> Router {
    Router::new()
        .nest("/v1/profile", profile::router())
        .nest("/v1/account", account::router())
        .nest("/v1/trips", trips::router())
        .nest("/v1/auth", auth::router())
        .nest("/v1/contact", contact::router())
        .nest("/v1/taxonomy", taxonomy::router())
        .nest("/v1/region", region::router())
        .route("/v1/ebird-proxy/", get(ebird_proxy::missing_path))
        .nest("/v1/ebird-proxy", ebird_proxy::router())
        .nest("/v1/participants", participants::router())
        .nest("/v1/admin", admin::router())
        .nest("/v1/saved-hotspots", saved_hotspots::router())
        .nest("/v1/hotspot-lists", hotspot_lists::router())
        .nest("/v1/hidden-hotspots", hidden_hotspots::router())
        .nest("/v1/hotspots", hotspots::router())
        .fallback(not_found)
        .layer(middleware::from_fn(method_not_allowed_as_not_found))
        .layer(DefaultBodyLimit::max(BODY_LIMIT_BYTES))
        .layer(middleware::from_fn(run_to_completion))
        .layer(middleware::from_fn_with_state(state.clone(), cors))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
