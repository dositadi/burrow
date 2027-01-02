//! The messages `burrow` and `burrow-server` send each other.
//!
//! The ones about the tunnel itself are below. Each travels as JSON in a WebSocket text
//! frame, such as `{"type":"hello","version":2}`. Requests and answers are in [`frame`],
//! and [`headers`] says which of their headers travel.
//! This crate holds no network code.

pub mod frame;
pub mod headers;

use serde::{Deserialize, Serialize};

/// Goes up whenever the JSON below changes in a way the other side can't read.
pub const PROTOCOL_VERSION: u32 = 2;

/// What the client may send. A separate type from [`ServerMessage`], so the compiler
/// stops either side from sending the other's messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ClientMessage {
    /// Always the first message.
    Hello { version: u32 },
}

/// What the server may send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ServerMessage {
    /// The tunnel is open.
    Welcome {
        tunnel_id: String,
        /// Where a teammate sends requests, such as `http://host:7000/t/k3x9q2mfa81zt0bw`.
        public_url: String,
    },
    /// The server refused the client, and closes the connection after this.
    Error { message: String },
}
