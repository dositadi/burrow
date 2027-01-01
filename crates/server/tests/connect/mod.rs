//! Opens tunnels the way the `burrow` command will. Messages are written as plain JSON,
//! not as `burrow-protocol` types, to check what really goes over the wire.

use std::net::TcpStream;

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use crate::{Server, spec};

struct Client(WebSocket<TcpStream>);

impl Client {
    fn connect(server: &Server) -> Self {
        let url = format!("ws://{}/connect", server.addr);
        let (socket, _) = tungstenite::client(url, server.connect()).expect("upgrade");
        Self(socket)
    }

    /// Connects, sends `first` and returns the client with the server's answer.
    fn say(server: &Server, first: impl Into<Message>) -> (Self, Value) {
        let mut client = Self::connect(server);
        client.0.send(first.into()).expect("send");
        let answer = client.read_json();
        (client, answer)
    }

    #[track_caller]
    fn read_json(&mut self) -> Value {
        let message = self.0.read().expect("a message");
        serde_json::from_str(message.to_text().expect("text")).expect("JSON")
    }

    /// Checks that the server refused the client for `reason`, then closed the connection.
    #[track_caller]
    fn assert_refused(mut self, answer: &Value, reason: &str) {
        spec::check_message("TunnelError", answer);
        assert_eq!(answer["message"], reason);
        let next = self.0.read().expect("a close message");
        assert!(next.is_close(), "expected a close, got {next:?}");
    }
}

fn hello() -> String {
    json!({"type": "hello", "version": 1}).to_string()
}

const UNSUPPORTED: &str = "Protocol version 2 is not supported. This server speaks version 1.";
const NO_HELLO: &str = "The first message must be a valid hello.";

#[test]
fn a_hello_gets_a_welcome_with_the_public_url() {
    let server = Server::start();

    let (_client, welcome) = Client::say(&server, hello());

    spec::check_message("Welcome", &welcome);
    let id = welcome["tunnel_id"].as_str().expect("an id");
    assert_eq!(
        welcome["public_url"],
        format!("http://{}/t/{id}", server.addr)
    );
}

#[test]
fn every_client_gets_its_own_id() {
    let server = Server::start();

    let (_first, one) = Client::say(&server, hello());
    let (_second, two) = Client::say(&server, hello());

    assert_ne!(one["tunnel_id"], two["tunnel_id"]);
}

#[test]
fn the_connection_stays_open_after_the_welcome() {
    let server = Server::start();
    let (mut client, _) = Client::say(&server, hello());

    client.0.send(Message::Ping("hi".into())).expect("send");

    let answer = client.0.read().expect("an answer");
    assert_eq!(answer, Message::Pong("hi".into()));
}

#[test]
fn another_version_is_refused() {
    let server = Server::start();
    let (client, answer) = Client::say(&server, json!({"type": "hello", "version": 2}).to_string());
    client.assert_refused(&answer, UNSUPPORTED);
}

/// A newer client may send fields this server doesn't know. The version is the real problem,
/// so the error must name that and not the field.
#[test]
fn another_version_is_refused_as_such_even_with_unknown_fields() {
    let server = Server::start();
    let hello = json!({"type": "hello", "version": 2, "token": "secret"});
    let (client, answer) = Client::say(&server, hello.to_string());
    client.assert_refused(&answer, UNSUPPORTED);
}

#[test]
fn anything_but_a_hello_is_refused() {
    let server = Server::start();
    let firsts = [
        Message::from("not json"),
        Message::from(json!({"type": "goodbye"}).to_string()),
        Message::from(json!({"type": "hello", "version": 1, "extra": true}).to_string()),
        // The right words, but in a binary frame.
        Message::from(hello().into_bytes()),
    ];

    for first in firsts {
        let (client, answer) = Client::say(&server, first);
        client.assert_refused(&answer, NO_HELLO);
    }
}

#[test]
fn a_client_that_disappears_does_not_affect_the_next_one() {
    let server = Server::start();
    drop(Client::connect(&server));
    drop(Client::say(&server, hello()));

    let (_client, answer) = Client::say(&server, hello());

    assert_eq!(answer["type"], "welcome");
}

#[test]
fn a_plain_request_is_a_json_400() {
    let response = Server::start().request("GET", "/connect");

    assert_eq!(response.status, 400);
    spec::check_response("GET", "/connect", &response);
    assert_eq!(response.json()["error"]["code"], "invalid_upgrade");
}

/// HTTP/1.0 has no upgrades, so the right headers aren't enough.
#[test]
fn a_connection_that_cannot_upgrade_is_a_json_426() {
    let response = Server::start().send(
        "GET /connect HTTP/1.0\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
    );

    assert_eq!(response.status, 426);
    spec::check_response("GET", "/connect", &response);
    assert_eq!(response.json()["error"]["code"], "upgrade_required");
}
