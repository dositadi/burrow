//! The public side of Burrow. Its endpoints are described in `api/openapi.yaml`.

pub mod args;
pub mod error;

use axum::{Json, Router, routing::get};
use serde::Serialize;

use crate::error::ApiError;

pub fn router() -> Router {
    Router::new()
        .route("/health", get(health))
        .fallback(async || ApiError::NotFound)
        // Covers only the routes above it, so add new routes before this line.
        .method_not_allowed_fallback(async || ApiError::MethodNotAllowed)
}

#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}
