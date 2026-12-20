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
}
