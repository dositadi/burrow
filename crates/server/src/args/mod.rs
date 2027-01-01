use std::net::SocketAddr;

use clap::Parser;

/// Give apps on people's laptops a public URL.
#[derive(Debug, Clone, Parser)]
#[command(version, about)]
pub struct Args {
    /// Address to listen on, such as 127.0.0.1:7000. Port 0 picks a free port
    #[arg(long)]
    pub addr: SocketAddr,
}
