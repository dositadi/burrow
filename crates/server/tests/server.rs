//! Runs the real `burrow-server` program and talks to it over the network.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    process::{Child, Command, Output, Stdio},
    time::Duration,
};

use serde_json::{Value, json};

mod connect;
mod spec;

/// A running server. It stops when this is dropped, even if the test fails.
struct Server {
    process: Child,
    addr: SocketAddr,
}

impl Server {
    /// Starts a server on a free port and waits until it says where it listens.
    fn start() -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_burrow-server"))
            .args(["--addr", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("start burrow-server");

        let mut line = String::new();
        BufReader::new(process.stdout.take().expect("stdout"))
            .read_line(&mut line)
            .expect("read stdout");
        let addr = line
            .trim_end()
            .strip_prefix("Listening on http://")
            .and_then(|addr| addr.parse().ok());

        let Some(addr) = addr else {
            // The process may have stopped already; that's fine.
            let _ = process.kill();
            let _ = process.wait();
            panic!("expected `Listening on http://<addr>`, got {line:?}");
        };
        Self { process, addr }
    }

    fn request(&self, method: &str, path: &str) -> Response {
        self.send(&format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.addr
        ))
    }

    /// Sends a request exactly as written.
    fn send(&self, request: &str) -> Response {
        let mut stream = self.connect();
        stream
            .write_all(request.as_bytes())
            .expect("send the request");

        let mut text = String::new();
        stream.read_to_string(&mut text).expect("read the response");
        Response::parse(&text)
    }

    /// Reading fails after a while, so a silent server fails the test instead of hanging it.
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(self.addr).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set a timeout");
        stream
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Nothing useful can be done if this fails.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Response {
    fn parse(text: &str) -> Self {
        let (head, body) = text.split_once("\r\n\r\n").expect("headers, then a body");
        let mut lines = head.lines();
        let status = lines
            .next()
            .and_then(|line| line.split(' ').nth(1))
            .and_then(|status| status.parse().ok())
            .expect("a status line");
        let headers = lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
            .collect();
        Self {
            status,
            headers,
            body: body.to_owned(),
        }
    }

    /// `name` in lower case.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
    }

    #[track_caller]
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("body is not JSON ({error}): {:?}", self.body))
    }
}

/// Runs a server that should stop by itself because of a mistake in its arguments.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_burrow-server"))
        .args(args)
        .output()
        .expect("run burrow-server")
}

#[test]
fn prints_the_real_port_when_asked_for_any_free_one() {
    assert_ne!(Server::start().addr.port(), 0);
}

#[test]
fn health_says_ok() {
    let response = Server::start().request("GET", "/health");

    assert_eq!(response.status, 200);
    spec::check_response("GET", "/health", &response);
    assert_eq!(response.json(), json!({"status": "ok"}));
}

#[test]
fn an_unknown_path_is_a_json_404() {
    let response = Server::start().request("GET", "/nope");

    assert_eq!(response.status, 404);
    spec::check_error(&response);
    assert_eq!(response.json()["error"]["code"], "not_found");
}

#[test]
fn a_wrong_method_is_a_json_405_that_names_the_right_ones() {
    let response = Server::start().request("POST", "/health");

    assert_eq!(response.status, 405);
    spec::check_error(&response);
    assert_eq!(response.json()["error"]["code"], "method_not_allowed");
    assert_eq!(response.header("allow"), Some("GET,HEAD"));
}

#[test]
fn refuses_an_address_without_a_port() {
    let output = run(&["--addr", "127.0.0.1"]);

    assert!(!output.status.success());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("invalid value '127.0.0.1'"), "{message}");
}

#[test]
fn says_which_address_is_taken() {
    let taken = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    let addr = taken.local_addr().expect("local address").to_string();

    let output = run(&["--addr", &addr]);

    assert!(!output.status.success());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains(&addr), "{message}");
    assert!(!message.contains("panicked"), "{message}");
}
