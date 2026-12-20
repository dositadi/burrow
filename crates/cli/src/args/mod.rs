use clap::Parser;

use crate::model::Path;

/// Forward one request to an app running on this machine.
#[derive(Debug, Clone, Parser)]
#[command(version, about)]
pub struct Args {
    /// Port your local app listens on
    #[arg(short, long)]
    pub port: u16,

    /// Path to request, such as /health or /users?page=2
    #[arg(short = 'a', long)]
    pub path: Path,
}
