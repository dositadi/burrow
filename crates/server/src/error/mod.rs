use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

/// Every error the server's own endpoints can answer with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiError {
    NotFound,
    MethodNotAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ErrorCode {
    NotFound,
    MethodNotAllowed,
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
        };

        let error = Details { code, message };
        (status, Json(Body { error })).into_response()
    }
}
