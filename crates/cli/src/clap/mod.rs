use clap::Parser;

use crate::model::{Path, PathError, Port};

#[derive(Debug, Clone, clap::Parser)]
#[command(version, about, long_about = None,)]
pub struct NewArgs {
    /// Name of the person to greet
    #[arg(short = 'p', long = "port")]
    port: u16,
    #[arg(short = 'a', long = "path")]
    path: String,
}

#[derive(Debug, Clone)]
pub struct Args {
    pub port: Port,
    pub path: Path,
}

impl Args {
    const LOCAL_HOST: &'static str = "127.0.0.1";

    pub fn format(&self) -> String {
        format!("http://{}:{}{}", Self::LOCAL_HOST, self.port.0, self.path.0)
    }

    pub fn port(&self) -> u16 {
        self.port.0
    }

    pub fn path(&self) -> String {
        self.path.0.clone()
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ArgsError {
    #[error("port error")]
    PortError,
    #[error("path error: {0}")]
    PathError(#[from] PathError),
}

pub fn get_args() -> Result<Args, ArgsError> {
    let values = NewArgs::parse();

    Ok(Args {
        path: Path::parse(&values.path)?,
        port: Port(values.port),
    })
}
