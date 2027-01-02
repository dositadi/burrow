//! Which headers travel through the tunnel.
//!
//! Most headers are part of the message, such as `Authorization`. Some only describe the
//! connection they came on, and a tunnel has three: caller to server, server to client,
//! and client to app. Those stay behind.

use crate::frame::Headers;

/// Only about one connection (RFC 9110, section 7.6.1).
const CONNECTION_HEADERS: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// Set again by whoever sends the request to the app, so the caller's would be wrong.
const REQUEST_HEADERS: [&str; 2] = ["host", "content-length"];

/// The headers of a request that should reach the app.
#[must_use]
pub fn clean_request(headers: Headers) -> Headers {
    let mut headers = clean(headers);
    headers.retain(|(name, _)| !is_one_of(name, &REQUEST_HEADERS));
    headers
}

/// The headers of an answer that should reach the caller.
///
/// `Content-Length` stays, because the answer to a `HEAD` has one without a body.
#[must_use]
pub fn clean_response(headers: Headers) -> Headers {
    clean(headers)
}

fn clean(mut headers: Headers) -> Headers {
    // `Connection: close, x-hop` says that `x-hop` is also only for this connection.
    let named: Vec<String> = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("connection"))
        .flat_map(|(_, value)| value.split(','))
        .map(|name| name.trim().to_owned())
        .collect();

    headers.retain(|(name, _)| !is_one_of(name, &CONNECTION_HEADERS) && !is_one_of(name, &named));
    
    headers
}

/// Header names are the same in upper and lower case.
fn is_one_of(name: &str, list: &[impl AsRef<str>]) -> bool {
    list.iter()
        .any(|other| name.eq_ignore_ascii_case(other.as_ref()))
}
