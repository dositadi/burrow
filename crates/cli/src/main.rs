use std::io::{self, Write};

use anyhow::Result;
use burrow_tunnel::{
    args::Args,
    forward::{Forward, Method},
};
use clap::Parser;

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let forward = Forward::new(args.port)?;
    let response = forward.forward(Method::GET, &args.path, None).await?;

    // Write the body as raw bytes, so images and other binary data arrive unchanged.
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{}", response.status)?;
    stdout.write_all(&response.body)?;
    stdout.flush()?;

    Ok(())
}
