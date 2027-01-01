//! The public side of Burrow. Its endpoints are described in `api/openapi.yaml`.

pub mod args;
pub mod error;
pub mod tunnel;

mod connect;

use std::net::SocketAddr;

use axum::{
    Json, Router,
    routing::{MethodRouter, get},
};
use serde::Serialize;

use crate::{error::ApiError, tunnel::Tunnels};

/// What every handler can use. Each request gets a clone, and the clones share `tunnels`.
#[derive(Debug, Clone)]
struct AppState {
    addr: SocketAddr,
    tunnels: Tunnels,
}

/// The server's own endpoints. A new one goes here and in `api/openapi.yaml`.
fn routes() -> [(&'static str, MethodRouter<AppState>); 2] {
    [
        ("/health", get(health)),
        ("/connect", get(connect::connect)),
    ]
}

/// The paths of the server's own endpoints, so a test can compare them with the spec.
pub fn paths() -> impl Iterator<Item = &'static str> {
    routes().into_iter().map(|(path, _)| path)
}

/// `addr` is where the server listens. Public URLs start with it.
pub fn router(addr: SocketAddr) -> Router {
    let state = AppState {
        addr,
        tunnels: Tunnels::default(),
    };

    routes()
        .into_iter()
        .fold(Router::new(), |router, (path, handler)| {
            router.route(path, handler)
        })
        .fallback(async || ApiError::NotFound)
        // Covers only the routes above it.
        .method_not_allowed_fallback(async || ApiError::MethodNotAllowed)
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}
