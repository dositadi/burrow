use axum::{
    Json,
    extract::ws::rejection::WebSocketUpgradeRejection,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

/// Every error the server's own endpoints can answer with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiError {
    NotFound,
    MethodNotAllowed,
    /// `/connect` was called without asking for a WebSocket.
    InvalidUpgrade,
    /// The request is right, but its connection can't become a WebSocket.
    UpgradeRequired,
}

impl From<WebSocketUpgradeRejection> for ApiError {
    fn from(rejection: WebSocketUpgradeRejection) -> Self {
        match rejection {
            WebSocketUpgradeRejection::ConnectionNotUpgradable(_) => Self::UpgradeRequired,
            // The others each name a missing or wrong header.
            _ => Self::InvalidUpgrade,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ErrorCode {
    NotFound,
    MethodNotAllowed,
    InvalidUpgrade,
    UpgradeRequired,
}

/// `{"error":{"code":"...","message":"..."}}`
#[derive(Debug, Serialize)]
struct Body {
    error: Details,
}

#[derive(Debug, Serialize)]
struct Details {
    /// Clients switch on this, so changing one breaks them.
    code: ErrorCode,
    /// For people. The wording may change.
    message: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                ErrorCode::NotFound,
                "There is nothing at this path.",
            ),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                ErrorCode::MethodNotAllowed,
                "This path doesn't accept this method.",
            ),
            Self::InvalidUpgrade => (
                StatusCode::BAD_REQUEST,
                ErrorCode::InvalidUpgrade,
                "This endpoint only accepts WebSocket connections.",
            ),
            Self::UpgradeRequired => (
                StatusCode::UPGRADE_REQUIRED,
                ErrorCode::UpgradeRequired,
                "This connection can't be upgraded to a WebSocket.",
            ),
        };

        let error = Details { code, message };
        (status, Json(Body { error })).into_response()
    }
}
