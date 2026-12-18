
#[derive(Debug, Clone)]
pub struct Port(pub u16);

#[derive(Debug, Clone)]
pub struct Path(pub String);

#[derive(Debug, Clone, thiserror::Error)]
pub enum PathError {
    #[error("path should start with /")]
    StartWithForwardSlash,
}

impl Path {
    pub fn parse(path: &str) -> Result<Self, PathError> {
        match path
            .chars()
            .next()
            .map(|c| c == '/')
            .ok_or(PathError::StartWithForwardSlash)?
        {
            true => Ok(Self(String::from(path))),
            _ => Err(PathError::StartWithForwardSlash),
        }
    }
}
