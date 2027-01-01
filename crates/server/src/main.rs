use std::io::{self, Write};

use anyhow::{Context, Result};
use burrow_server::{args::Args, router};
use clap::Parser;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let listener = TcpListener::bind(args.addr)
        .await
        .with_context(|| format!("could not listen on {}", args.addr))?;

    // Ask the listener, not `args`: with port 0, only the listener knows the real port.
    let addr = listener.local_addr()?;

    // Whoever started the server may be waiting for this line, so send it right away.
    let mut stdout = io::stdout();
    writeln!(stdout, "Listening on http://{addr}")?;
    stdout.flush()?;

    axum::serve(listener, router(addr)).await?;
    Ok(())
}
