use std::error::Error;

use reqwest::{Body, Client, Error as ReqwestError, Response, StatusCode, Url, redirect};

#[derive(Debug)]
pub struct ForwardResponse(StatusCode, String);

impl ForwardResponse {
    pub fn new(code: StatusCode, body: String) -> Self {
        Self(code, body)
    }

    pub fn status(&self) -> StatusCode {
        self.0
    }

    pub fn status_as_str(&self) -> String {
        self.0.to_string()
    }

    pub fn body(&self) -> String {
        self.1.clone()
    }
}

pub type BoxError = Box<dyn Send + Sync + Error + 'static>;
pub trait FromResponse {
    fn from_response(
        &self,
        response: Response,
    ) -> impl Future<Output = Result<ForwardResponse, BoxError>>;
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

#[derive(Debug)]
pub struct Forward {
    pub url: Url,
    pub client: reqwest::Client,
}

#[derive(Debug, thiserror::Error)]
pub enum ForwardError {
    #[error("invalid url")]
    InvalidUrl,
    #[error("request error: {0}")]
    RequestError(#[source] ReqwestError),
    #[error("request error: {0}")]
    BoxError(#[source] BoxError),
}

impl Forward {
    pub fn new(url: &str) -> Result<Self, ForwardError> {
        let Ok(url) = Url::parse(url) else {
            return Err(ForwardError::InvalidUrl);
        };

        let client = reqwest::ClientBuilder::new()
            .redirect(redirect::Policy::none())
            .build()
            .map_err(ForwardError::RequestError)?;

        Ok(Forward {
            url: url,
            client: client,
        })
    }

    pub fn url(&self) -> Url {
        self.url.clone()
    }

    pub async fn forward<S>(
        &self,
        method: Method,
        body: Option<S>,
        output: impl FromResponse,
    ) -> Result<ForwardResponse, ForwardError>
    where
        S: Into<Body>,
    {
        match method {
            Method::Delete => handle_delete(&self.client, self.url(), body, output).await,
            Method::Get => handle_get(&self.client, self.url(), body, output).await,
            Method::Options => handle_options(&self.client, self.url(), output).await,
            Method::Patch => handle_patch(&self.client, self.url(), body, output).await,
            Method::Post => handle_post(&self.client, self.url(), body, output).await,
            Method::Put => handle_put(&self.client, self.url(), body, output).await,
        }
    }
}

async fn handle_get<'a, S>(
    client: &Client,
    url: Url,
    body: Option<S>,
    output: impl FromResponse,
) -> Result<ForwardResponse, ForwardError>
where
    S: Into<Body>,
{
    let req = client.get(url);

    let req = match body {
        Some(body) => req.body(body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_put<S>(
    client: &Client,
    url: Url,
    body: Option<S>,
    output: impl FromResponse,
) -> Result<ForwardResponse, ForwardError>
where
    S: Into<Body>,
{
    let req = client.put(url);

    let req = match body {
        Some(body) => req.body(body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_patch<S>(
    client: &Client,
    url: Url,
    body: Option<S>,
    output: impl FromResponse,
) -> Result<ForwardResponse, ForwardError>
where
    S: Into<Body>,
{
    let req = client.patch(url);

    let req = match body {
        Some(body) => req.body(body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_delete<S>(
    client: &Client,
    url: Url,
    body: Option<S>,
    output: impl FromResponse,
) -> Result<ForwardResponse, ForwardError>
where
    S: Into<Body>,
{
    let req = client.delete(url);

    let req = match body {
        Some(body) => req.body(body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_post<S>(
    client: &Client,
    url: Url,
    body: Option<S>,
    output: impl FromResponse,
) -> Result<ForwardResponse, ForwardError>
where
    S: Into<Body>,
{
    let req = client.post(url);

    let req = match body {
        Some(body) => req.body(body),
        None => req,
    };

    Ok(output
        .from_response(req.send().await.map_err(ForwardError::RequestError)?)
        .await
        .map_err(ForwardError::BoxError)?)
}

async fn handle_options(
    client: &Client,
    url: Url,
    output: impl FromResponse,
) -> Result<ForwardResponse, ForwardError>
where
{
    Ok(output
        .from_response(
            client
                .post(url)
                .send()
                .await
                .map_err(ForwardError::RequestError)?,
        )
        .await
        .map_err(ForwardError::BoxError)?)
}
