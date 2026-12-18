use anyhow::Result;
use burrow_tunnel::{
    clap::get_args,
    forward::{self, BoxError, Forward, ForwardError, FromResponse},
};
use reqwest::StatusCode;
use serde::de::DeserializeOwned;

#[tokio::main]
async fn main() -> Result<()> {
    let args = get_args()?;

    println!("port: {}, path: {}", args.port(), args.path());

    let forward = Forward::new(args.format().as_ref())?;

    let method = forward::Method::Get;

    let holder = Response::new(String::default());

    let placeholder_body: Option<String> = None;

    let resp = forward.forward(method, placeholder_body, holder).await?;

    println!("{}\n{}", resp.0, resp.1);

    Ok(())
}

#[derive(Debug, Clone)]
pub struct Response<T>(T)
where
    T: DeserializeOwned + Default + Sized + Clone;

#[derive(Debug, thiserror::Error)]
#[error("response error: {0}")]
pub struct ResponseError(#[from] ForwardError);

impl<T> Response<T>
where
    T: DeserializeOwned + Default + Sized + Clone,
{
    pub fn new(holder: T) -> Self {
        Self(holder)
    }

    pub fn get_resp(&self) -> T {
        self.0.clone()
    }
}

impl<T> FromResponse<T> for Response<T>
where
    T: DeserializeOwned + Default + Sized + Clone,
{
    async fn from_response(
        &self,
        response: reqwest::Response,
    ) -> std::prelude::v1::Result<(StatusCode, T), BoxError> {
        let status = response.status();

        let body = response.json::<T>().await?;

        Ok((status, body))
    }
}
