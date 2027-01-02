use std::io::{self, Write};

use anyhow::Result;
use burrow_tunnel::{
    args::{Args, Command},
    connect::Tunnel,
    forward::{Forward, ForwardRequest, Method},
    model::{Path, ServerUrl},
};
use clap::Parser;

#[tokio::main]
async fn main() -> Result<()> {
    match Args::parse().command {
        Command::Send { port, path } => send(port, path).await,
        Command::Connect { port, server } => connect(port, &server).await,
    }
}

/// Sends one request to the local app and prints its response.
async fn send(port: u16, path: Path) -> Result<()> {
    let forward = Forward::new(port)?;
    let response = forward
        .forward(ForwardRequest {
            method: Method::GET,
            path,
            headers: Vec::new(),
            body: None,
        })
        .await?;

    // Write the body as raw bytes, so images and other binary data arrive unchanged.
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{}", response.status)?;
    stdout.write_all(&response.body)?;
    stdout.flush()?;

    Ok(())
}

/// Opens a tunnel, prints its public URL and keeps it open. Only ever ends with an error.
async fn connect(port: u16, server: &ServerUrl) -> Result<()> {
    let tunnel = Tunnel::open(server).await?;

    // Another program may be waiting for this line, so send it right away.
    let mut stdout = io::stdout();
    writeln!(
        stdout,
        "Forwarding {} -> http://127.0.0.1:{port}",
        tunnel.public_url()
    )?;
    stdout.flush()?;

    Err(tunnel.stay_open().await.into())
}
