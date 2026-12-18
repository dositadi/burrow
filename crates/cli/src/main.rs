use anyhow::Result;
use burrow_tunnel::{
    clap::get_args,
    forward::{self, BoxError, Forward, ForwardError, ForwardResponse, FromResponse},
};

#[tokio::main]
async fn main() -> Result<()> {
    let args = get_args()?;

    let forward = Forward::new(args.format().as_ref())?;

    let method = forward::Method::Get;

    let holder = Response::new(String::default());

    let placeholder_body: Option<String> = None;

    let resp = forward.forward(method, placeholder_body, holder).await?;

    let print = format!("{}\n{}", resp.status_as_str(), resp.body());

    //if resp.status().is_redirection() {
    //println!("{}", resp.status_as_str())
    //}

    println!("{}", print);

    Ok(())
}

#[derive(Debug, Clone)]
pub struct Response(String);

#[derive(Debug, thiserror::Error)]
#[error("response error: {0}")]
pub struct ResponseError(#[from] ForwardError);

impl Response {
    pub fn new(holder: String) -> Self {
        Self(holder)
    }

    pub fn resp(&self) -> String {
        self.0.clone()
    }
}

impl FromResponse for Response {
    async fn from_response(
        &self,
        response: reqwest::Response,
    ) -> std::prelude::v1::Result<ForwardResponse, BoxError> {
        let status = response.status();
        let body = response.text().await?;

        Ok(ForwardResponse::new(status, body))
    }
}
