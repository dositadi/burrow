//! The laptop's half of a tunnel: connects to the public server and stays connected.

use burrow_protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{self, Message},
};

use crate::model::ServerUrl;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Why there is no tunnel, or no longer one.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("could not connect to {server}")]
    Unreachable {
        server: ServerUrl,
        // Boxed because it is large, and every `Result` here would be as large.
        #[source]
        source: Box<tungstenite::Error>,
    },
    /// Holds the server's own reason.
    #[error("the server refused: {0}")]
    Refused(String),
    #[error("lost the connection to the server")]
    Lost(#[source] Option<Box<tungstenite::Error>>),
    #[error("the server sent a message burrow doesn't understand")]
    UnexpectedMessage,
}

/// An open tunnel. It closes when this is dropped.
#[derive(Debug)]
pub struct Tunnel {
    socket: Socket,
    public_url: String,
}

impl Tunnel {
    /// Connects, says hello and waits for the server's welcome.
    pub async fn open(server: &ServerUrl) -> Result<Self, ConnectError> {
        let (mut socket, _) =
            connect_async(format!("{server}/connect"))
                .await
                .map_err(|source| ConnectError::Unreachable {
                    server: server.clone(),
                    source: Box::new(source),
                })?;

        socket.send(hello()).await.map_err(lost)?;

        match read(&mut socket).await? {
            ServerMessage::Welcome { public_url, .. } => Ok(Self { socket, public_url }),
            ServerMessage::Error { message } => Err(ConnectError::Refused(message)),
        }
    }

    /// Where a teammate sends requests.
    #[must_use]
    pub fn public_url(&self) -> &str {
        &self.public_url
    }

    /// Stays connected for as long as possible. Returns why the tunnel ended.
    pub async fn stay_open(mut self) -> ConnectError {
        // Reading is also what answers the server's pings.
        match read(&mut self.socket).await {
            // The server has nothing to send after the welcome, until requests come (stage 3).
            Ok(_) => ConnectError::UnexpectedMessage,
            Err(error) => error,
        }
    }
}

fn hello() -> Message {
    let hello = ClientMessage::Hello {
        version: PROTOCOL_VERSION,
    };
    Message::from(serde_json::to_string(&hello).expect("a hello is always valid JSON"))
}

/// Waits for the server's next message, however long that takes.
async fn read(socket: &mut Socket) -> Result<ServerMessage, ConnectError> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).map_err(|_| ConnectError::UnexpectedMessage);
            }
            // The library has already dealt with these.
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            Some(Ok(Message::Close(_))) | None => return Err(ConnectError::Lost(None)),
            Some(Ok(Message::Binary(_) | Message::Frame(_))) => {
                return Err(ConnectError::UnexpectedMessage);
            }
            Some(Err(error)) => return Err(lost(error)),
        }
    }
}

fn lost(error: tungstenite::Error) -> ConnectError {
    ConnectError::Lost(Some(Box::new(error)))
}
