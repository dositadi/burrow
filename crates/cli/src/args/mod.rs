use clap::{Parser, Subcommand};

use crate::model::{Path, ServerUrl};

/// Give an app on this machine a public URL.
#[derive(Debug, Clone, Parser)]
// Without `name`, `--version` shows the package's name, `burrow-tunnel`.
#[command(name = "burrow", version)]
pub struct Args {
    #[command(subcommand)]
    pub command: Command,
}

/// The first word after `burrow`.
#[derive(Debug, Clone, Subcommand)]
pub enum Command {
    /// Send one request to an app on this machine
    Send {
        /// Port your local app listens on
        #[arg(short, long)]
        port: u16,

        /// Path to request, such as /health or /users?page=2
        #[arg(short = 'a', long)]
        path: Path,
    },

    /// Open a tunnel, so others can reach an app on this machine (not ready yet)
    Connect {
        /// Port your local app listens on
        #[arg(short, long)]
        port: u16,

        /// Public server to connect to
        #[arg(short, long, value_name = "ws://HOST:PORT")]
        server: ServerUrl,
    },
}
