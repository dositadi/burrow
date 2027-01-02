use std::{fmt, str::FromStr};

/// A request path on the local app, such as `/health` or `/users?page=2`.
///
/// It always starts with `/`, so it can never change which host the request goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    #[error("path must start with /")]
    MissingLeadingSlash,
}

impl Path {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// `clap` uses this to turn `--path` into a `Path`, and shows the error if it fails.
impl FromStr for Path {
    type Err = PathError;

    fn from_str(path: &str) -> Result<Self, Self::Err> {
        if path.starts_with('/') {
            Ok(Self(path.to_owned()))
        } else {
            Err(PathError::MissingLeadingSlash)
        }
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where the public server is, such as `ws://127.0.0.1:7000`.
///
/// Only a host and maybe a port, because `burrow` adds the path itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerUrl(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServerUrlError {
    #[error("server must start with ws://")]
    NotWs,
    #[error("server must be only a host and port, such as ws://127.0.0.1:7000")]
    NotOnlyAHost,
}

impl FromStr for ServerUrl {
    type Err = ServerUrlError;

    fn from_str(url: &str) -> Result<Self, Self::Err> {
        let host = url.strip_prefix("ws://").ok_or(ServerUrlError::NotWs)?;
        let host = host.strip_suffix('/').unwrap_or(host);

        let more_than_a_host = |c: char| matches!(c, '/' | '?' | '#') || c.is_whitespace();
        if host.is_empty() || host.contains(more_than_a_host) {
            return Err(ServerUrlError::NotOnlyAHost);
        }
        Ok(Self(format!("ws://{host}")))
    }
}

impl fmt::Display for ServerUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_paths_that_start_with_a_slash() {
        for path in ["/", "/health", "/users?page=2&sort=name", "//not-a-host"] {
            assert_eq!(
                path.parse::<Path>().map(|p| p.to_string()),
                Ok(path.to_owned())
            );
        }
    }

    #[test]
    fn rejects_paths_without_a_leading_slash() {
        for path in ["", "health", "http://example.com/"] {
            assert_eq!(path.parse::<Path>(), Err(PathError::MissingLeadingSlash));
        }
    }

    #[test]
    fn accepts_a_ws_server_with_or_without_a_port() {
        for url in [
            "ws://127.0.0.1:7000",
            "ws://tunnel.example.com",
            "ws://[::1]:7000",
        ] {
            assert_eq!(
                url.parse::<ServerUrl>().map(|u| u.to_string()),
                Ok(url.to_owned())
            );
        }
    }

    /// People paste addresses with one, and `//connect` would not be found.
    #[test]
    fn drops_the_slash_at_the_end_of_a_server() {
        assert_eq!(
            "ws://127.0.0.1:7000/".parse::<ServerUrl>(),
            "ws://127.0.0.1:7000".parse::<ServerUrl>()
        );
    }

    #[test]
    fn rejects_a_server_that_is_not_ws() {
        for url in ["", "127.0.0.1:7000", "http://127.0.0.1", "wss://127.0.0.1"] {
            assert_eq!(
                url.parse::<ServerUrl>(),
                Err(ServerUrlError::NotWs),
                "{url}"
            );
        }
    }

    #[test]
    fn rejects_a_server_with_more_than_a_host() {
        for url in [
            "ws://",
            "ws:///",
            "ws://host/connect",
            "ws://host?a=1",
            "ws://host#top",
            "ws://my host",
        ] {
            assert_eq!(
                url.parse::<ServerUrl>(),
                Err(ServerUrlError::NotOnlyAHost),
                "{url}"
            );
        }
    }
}
