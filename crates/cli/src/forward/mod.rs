use std::time::Duration;

use bytes::Bytes;
use reqwest::{Client, StatusCode, redirect};

use crate::model::Path;

// Callers can name the method without depending on `reqwest` themselves.
pub use reqwest::Method;

const LOCAL_HOST: &str = "127.0.0.1";

/// How long to wait for the local app before giving up.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What the local app answered.
#[derive(Debug, Clone)]
pub struct ForwardResponse {
    pub status: StatusCode,
    /// The exact bytes the app sent; never parsed, so any content type works.
    pub body: Bytes,
}

#[derive(Debug, thiserror::Error)]
pub enum ForwardError {
    #[error("could not set up the HTTP client")]
    Client(#[source] reqwest::Error),
    #[error("could not reach {address}")]
    Unreachable {
        address: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("{address} answered, but its body could not be read")]
    Body {
        address: String,
        #[source]
        source: reqwest::Error,
    },
}

/// Sends requests to an app listening on this machine.
#[derive(Debug, Clone)]
pub struct Forward {
    client: Client,
    /// Such as `127.0.0.1:8080`.
    address: String,
}

impl Forward {
    pub fn new(port: u16) -> Result<Self, ForwardError> {
        let client = Client::builder()
            // The caller decides whether to follow a redirect, not the tunnel.
            .redirect(redirect::Policy::none())
            .timeout(TIMEOUT)
            .no_proxy()
            .build()
            .map_err(ForwardError::Client)?;

        Ok(Self {
            client,
            address: format!("{LOCAL_HOST}:{port}"),
        })
    }

    /// Sends one request and returns the response as it came, whatever its status.
    pub async fn forward(
        &self,
        method: Method,
        path: &Path,
        body: Option<Bytes>,
    ) -> Result<ForwardResponse, ForwardError> {
        let url = format!("http://{}{path}", self.address);

        let mut request = self.client.request(method, url);
        if let Some(body) = body {
            request = request.body(body);
        }

        let response = request
            .send()
            .await
            .map_err(|source| ForwardError::Unreachable {
                address: self.address.clone(),
                source,
            })?;

        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|source| ForwardError::Body {
                address: self.address.clone(),
                source,
            })?;

        Ok(ForwardResponse { status, body })
    }
}
