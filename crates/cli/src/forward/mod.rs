use std::error::Error;

use reqwest::{Error as ReqwestError, Response, StatusCode, Url};
use serde::{Serialize, de::DeserializeOwned};

pub type ForwardResponse<T> = (StatusCode, T);

pub type BoxError = Box<dyn Send + Sync + Error + 'static>;
pub trait FromResponse<T>
where
    T: DeserializeOwned + Default + Sized + Clone,
{
    fn from_response(
        &self,
        response: Response,
    ) -> impl Future<Output = Result<ForwardResponse<T>, BoxError>>;
}

#[derive(Debug, Clone)]
pub struct Forward(pub Url);

#[derive(Debug, thiserror::Error)]
pub enum ForwardError {
    #[error("invalid url")]
    InvalidUrl,
    #[error("request error: {0}")]
    RequestError(#[source] ReqwestError),
    #[error("request error: {0}")]
    BoxError(#[source] BoxError),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Method {
    Get,
    Post,
    Delete,
    Patch,
    Options,
    Put,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid Method")]
pub struct InvalidMethod;

impl Method {
    pub fn parse(method: &str) -> Result<Self, InvalidMethod> {
        match method {
            "get" | "Get" | "GET" => Ok(Self::Get),
            "put" | "Put" | "PUT" => Ok(Self::Put),
            "patch" | "Patch" | "PATCH" => Ok(Self::Patch),
            "delete" | "Delete" | "DELETE" => Ok(Self::Delete),
            "post" | "Post" | "POST" => Ok(Self::Post),
            "options" | "Options" | "OPTIONS" => Ok(Self::Options),
            _ => Err(InvalidMethod),
        }
    }

    pub fn to_str(&self) -> String {
        match self {
            Self::Delete => "delete".to_owned(),
            Self::Get => "get".to_owned(),
            Self::Options => "options".to_owned(),
            Self::Patch => "patch".to_owned(),
            Self::Post => "post".to_owned(),
            Self::Put => "put".to_owned(),
        }
    }
}

impl Forward {
    pub fn new(url: &str) -> Result<Self, ForwardError> {
        let Ok(url) = Url::parse(url) else {
            return Err(ForwardError::InvalidUrl);
        };

        Ok(Forward(url))
    }

    pub fn url(&self) -> Url {
        self.0.clone()
    }

    pub async fn forward<S, T>(
        &self,
        method: Method,
        body: Option<S>,
        output: impl FromResponse<T>,
    ) -> Result<ForwardResponse<T>, ForwardError>
    where
        S: Serialize,
        T: DeserializeOwned + Default + Sized + Clone,
    {
        match method {
            Method::Delete => handle_delete(self.url(), body, output).await,
            Method::Get => handle_get(self.url(), body, output).await,
            Method::Options => handle_options(self.url(), output).await,
            Method::Patch => handle_patch(self.url(), body, output).await,
            Method::Post => handle_post(self.url(), body, output).await,
            Method::Put => handle_put(self.url(), body, output).await,
        }
    }
}

async fn handle_get<S, T>(
    url: Url,
    body: Option<S>,
    output: impl FromResponse<T>,
) -> Result<ForwardResponse<T>, ForwardError>
where
    S: Serialize,
    T: DeserializeOwned + Default + Sized + Clone,
{
    let req = reqwest::Client::new().get(url);

    let req = match body {
        Some(body) => req.json(&body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_put<S, T>(
    url: Url,
    body: Option<S>,
    output: impl FromResponse<T>,
) -> Result<ForwardResponse<T>, ForwardError>
where
    T: DeserializeOwned + Default + Sized + Clone,
    S: Serialize,
{
    let req = reqwest::Client::new().put(url);

    let req = match body {
        Some(body) => req.json(&body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_patch<S, T>(
    url: Url,
    body: Option<S>,
    output: impl FromResponse<T>,
) -> Result<ForwardResponse<T>, ForwardError>
where
    S: Serialize,
    T: DeserializeOwned + Default + Sized + Clone,
{
    let req = reqwest::Client::new().patch(url);

    let req = match body {
        Some(body) => req.json(&body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_delete<S, T>(
    url: Url,
    body: Option<S>,
    output: impl FromResponse<T>,
) -> Result<ForwardResponse<T>, ForwardError>
where
    S: Serialize,
    T: DeserializeOwned + Default + Sized + Clone,
{
    let req = reqwest::Client::new().delete(url);

    let req = match body {
        Some(body) => req.json(&body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_post<S, T>(
    url: Url,
    body: Option<S>,
    output: impl FromResponse<T>,
) -> Result<ForwardResponse<T>, ForwardError>
where
    S: Serialize,
    T: DeserializeOwned + Default + Sized + Clone,
{
    let req = reqwest::Client::new().post(url);

    let req = match body {
        Some(body) => req.json(&body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_options<T>(
    url: Url,
    output: impl FromResponse<T>,
) -> Result<ForwardResponse<T>, ForwardError>
where
    T: DeserializeOwned + Default + Sized + Clone,
{
    Ok(output
        .from_response(
            reqwest::Client::new()
                .post(url)
                .send()
                .await
                .map_err(ForwardError::RequestError)?,
        )
        .await
        .map_err(ForwardError::BoxError)?)
}
