use std::io::{self, Write};

use anyhow::{Result, bail};
use burrow_tunnel::{
    args::{Args, Command},
    forward::{Forward, Method},
    model::Path,
};
use clap::Parser;

#[tokio::main]
async fn main() -> Result<()> {
    match Args::parse().command {
        Command::Send { port, path } => send(port, &path).await,
        // Step 2.10 opens the tunnel here.
        Command::Connect { port, server } => {
            bail!("connect is not ready yet: can't open a tunnel from {server} to port {port}")
        }
    }
}

/// Sends one request to the local app and prints its response.
async fn send(port: u16, path: &Path) -> Result<()> {
    let forward = Forward::new(port)?;
    let response = forward.forward(Method::GET, path, None).await?;

    // Write the body as raw bytes, so images and other binary data arrive unchanged.
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{}", response.status)?;
    stdout.write_all(&response.body)?;
    stdout.flush()?;

    Ok(())
}
