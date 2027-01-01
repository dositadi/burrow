//! `GET /connect`: a `burrow` command opens its tunnel here.

use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection},
    },
    response::Response,
};
use burrow_protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use serde::Deserialize;

use crate::{AppState, error::ApiError};

/// Why a client didn't get a tunnel. The client sees this text.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum HandshakeError {
    #[error("The first message must be a valid hello.")]
    NoHello,
    #[error(
        "Protocol version {0} is not supported. This server speaks version {PROTOCOL_VERSION}."
    )]
    UnsupportedVersion(u32),
}

pub async fn connect(
    State(state): State<AppState>,
    // Taken as a `Result`, because axum's own rejection is plain text and ours is JSON.
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response, ApiError> {
    Ok(upgrade?.on_upgrade(|socket| run(socket, state)))
}

/// Runs for as long as the client is connected.
async fn run(mut socket: WebSocket, state: AppState) {
    if let Err(error) = handshake(&mut socket).await {
        let message = error.to_string();
        // If either of these fails, the client is gone and there is no one left to tell.
        let _ = send(&mut socket, &ServerMessage::Error { message }).await;
        let _ = socket.send(Message::Close(None)).await;
        return;
    }

    // Closes when this function returns, whichever way that happens.
    let tunnel = state.tunnels.open();
    let welcome = ServerMessage::Welcome {
        tunnel_id: tunnel.id().to_string(),
        public_url: format!("http://{}/t/{}", state.addr, tunnel.id()),
    };

    if send(&mut socket, &welcome).await.is_err() {
        return;
    }

    // Nothing to do with messages yet, but reading is what answers pings and notices
    // that the client has left.
    while let Some(Ok(_)) = socket.recv().await {}
}

async fn handshake(socket: &mut WebSocket) -> Result<(), HandshakeError> {
    match socket.recv().await {
        Some(Ok(Message::Text(text))) => check_hello(&text),
        _ => Err(HandshakeError::NoHello),
    }
}

fn check_hello(text: &str) -> Result<(), HandshakeError> {
    /// Any version's hello. It ignores the fields it doesn't know, so a newer client is
    /// told that its version is the problem, not its fields.
    #[derive(Deserialize)]
    struct AnyHello {
        version: u32,
    }

    let AnyHello { version } = serde_json::from_str(text).map_err(|_| HandshakeError::NoHello)?;

    if version != PROTOCOL_VERSION {
        return Err(HandshakeError::UnsupportedVersion(version));
    }

    // The version is ours, so now the message must fit exactly.
    match serde_json::from_str(text) {
        Ok(ClientMessage::Hello { .. }) => Ok(()),
        Err(_) => Err(HandshakeError::NoHello),
    }
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    let text = serde_json::to_string(message).map_err(axum::Error::new)?;
    
    socket.send(Message::from(text)).await
}
