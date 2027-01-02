use std::time::Duration;

use burrow_protocol::{
    frame::Headers,
    headers::{clean_request, clean_response},
};
use bytes::Bytes;
use reqwest::{
    Client, StatusCode,
    header::{HeaderMap, HeaderName, HeaderValue},
    redirect,
};

use crate::model::Path;

// Callers can name the method without depending on `reqwest` themselves.
pub use reqwest::Method;

const LOCAL_HOST: &str = "127.0.0.1";

/// How long to wait for the local app before giving up.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What to ask the local app.
#[derive(Debug, Clone)]
pub struct ForwardRequest {
    pub method: Method,
    pub path: Path,
    pub headers: Headers,
    pub body: Option<Bytes>,
}

/// What the local app answered.
#[derive(Debug, Clone)]
pub struct ForwardResponse {
    pub status: StatusCode,
    pub headers: Headers,
    /// The exact bytes the app sent; never parsed, so any content type works.
    pub body: Bytes,
}

#[derive(Debug, thiserror::Error)]
pub enum ForwardError {
    #[error("could not set up the HTTP client")]
    Client(#[source] reqwest::Error),
    #[error("the header {name:?} is not valid")]
    InvalidHeader { name: String },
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

    /// Sends one request and returns the response as it came, whatever its status. Only
    /// the headers about the connection are left out, both ways.
    pub async fn forward(&self, request: ForwardRequest) -> Result<ForwardResponse, ForwardError> {
        let url = format!("http://{}{}", self.address, request.path);
        let headers = to_header_map(clean_request(request.headers))?;

        let mut builder = self.client.request(request.method, url).headers(headers);
        if let Some(body) = request.body {
            builder = builder.body(body);
        }

        let response = builder
            .send()
            .await
            .map_err(|source| ForwardError::Unreachable {
                address: self.address.clone(),
                source,
            })?;

        let status = response.status();
        let headers = clean_response(from_header_map(response.headers()));
        let body = response
            .bytes()
            .await
            .map_err(|source| ForwardError::Body {
                address: self.address.clone(),
                source,
            })?;

        Ok(ForwardResponse {
            status,
            headers,
            body,
        })
    }
}

fn to_header_map(headers: Headers) -> Result<HeaderMap, ForwardError> {
    let mut map = HeaderMap::with_capacity(headers.len());
    for (name, value) in headers {
        let Some((key, value)) = to_header(&name, &value) else {
            return Err(ForwardError::InvalidHeader { name });
        };
        // Not `insert`, which would drop an earlier value of the same name.
        map.append(key, value);
    }
    Ok(map)
}

fn to_header(name: &str, value: &str) -> Option<(HeaderName, HeaderValue)> {
    // Each character stands for one byte; see `Headers`.
    let value: Vec<u8> = value
        .chars()
        .map(u8::try_from)
        .collect::<Result<_, _>>()
        .ok()?;

    Some((name.parse().ok()?, HeaderValue::from_bytes(&value).ok()?))
}

fn from_header_map(map: &HeaderMap) -> Headers {
    map.iter()
        .map(|(name, value)| {
            let value = value.as_bytes().iter().copied().map(char::from).collect();
            
            (name.to_string(), value)
        })
        .collect()
}
