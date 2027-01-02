//! Calling a local app: with `burrow send --port <PORT> --path <PATH>`, and with `Forward`.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Command, Output},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use burrow_protocol::frame::Headers;
use burrow_tunnel::forward::{Forward, ForwardError, ForwardRequest, ForwardResponse, Method};
use bytes::Bytes;

/// Starts an app that answers one request with `response`.
/// Returns its port and a channel that receives the request line and the headers.
fn local_app(response: &'static str) -> (u16, Receiver<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    let port = listener.local_addr().expect("local address").port();
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept a connection");
        // A request that says it is longer than it is must not hang the test.
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a time limit");
        let mut reader = BufReader::new(stream.try_clone().expect("clone the stream"));
        let head: Vec<String> = reader
            .by_ref()
            .lines()
            .map(|line| line.expect("valid text"))
            .take_while(|line| !line.is_empty())
            .collect();

        // Read the request to its end, so closing the socket doesn't reset it.
        let length = values(&head, "content-length")
            .first()
            .map_or(0, |length| length.parse().expect("a number"));
        let _ = reader.read_exact(&mut vec![0; length]);

        stream
            .write_all(response.as_bytes())
            .expect("write the response");
        // The test may have finished already; that's fine.
        let _ = sender.send(head);
    });

    (port, receiver)
}

/// Every value the app received for a header.
fn values<'a>(head: &'a [String], name: &str) -> Vec<&'a str> {
    head.iter()
        .skip(1)
        .filter_map(|line| line.split_once(": "))
        .filter(|(found, _)| found.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
        .collect()
}

fn received(requests: &Receiver<Vec<String>>) -> Vec<String> {
    requests
        .recv_timeout(Duration::from_secs(5))
        .expect("the local app should receive a request")
}

fn headers(list: &[(&str, &str)]) -> Headers {
    list.iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

/// Sends a `POST` with these headers and the body `hi`.
async fn post(port: u16, list: &[(&str, &str)]) -> Result<ForwardResponse, ForwardError> {
    Forward::new(port)
        .expect("set up")
        .forward(ForwardRequest {
            method: Method::POST,
            path: "/users".parse().expect("a path"),
            headers: headers(list),
            body: Some(Bytes::from_static(b"hi")),
        })
        .await
}

/// Runs the real `burrow` binary.
fn burrow(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_burrow"))
        .args(args)
        .output()
        .expect("run burrow")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_the_status_then_the_body() {
    let (port, _) =
        local_app("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello");

    let output = burrow(&["send", "--port", &port.to_string(), "--path", "/health"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output).trim_end(), "200 OK\nhello");
}

#[test]
fn sends_the_path_and_query_unchanged() {
    let (port, requests) = local_app("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");

    burrow(&[
        "send",
        "--port",
        &port.to_string(),
        "--path",
        "/users?page=2&sort=name",
    ]);

    assert_eq!(
        received(&requests)[0],
        "GET /users?page=2&sort=name HTTP/1.1"
    );
}

/// The app answered, so forwarding worked, even though the answer is an error.
#[test]
fn an_error_status_from_the_app_is_not_a_burrow_failure() {
    let (port, _) = local_app(
        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 4\r\nConnection: close\r\n\r\noops",
    );

    let output = burrow(&["send", "--port", &port.to_string(), "--path", "/"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output).trim_end(),
        "500 Internal Server Error\noops"
    );
}

/// The caller decides whether to follow a redirect, not the tunnel.
#[test]
fn returns_a_redirect_instead_of_following_it() {
    let (port, _) = local_app(
        "HTTP/1.1 302 Found\r\nLocation: /login\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );

    let output = burrow(&["send", "--port", &port.to_string(), "--path", "/"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output).trim_end(), "302 Found");
}

/// The app is on this machine, so a proxy could never reach it.
#[test]
fn ignores_the_proxy_set_on_this_machine() {
    let (port, _) =
        local_app("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello");

    let output = Command::new(env!("CARGO_BIN_EXE_burrow"))
        .args(["send", "--port", &port.to_string(), "--path", "/"])
        // Nothing listens on port 1, so using the proxy fails at once.
        .env("http_proxy", "http://127.0.0.1:1")
        // Either of these would hide the bug.
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .output()
        .expect("run burrow");

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output).trim_end(), "200 OK\nhello");
}

#[test]
fn says_which_address_failed_when_the_app_is_not_running() {
    // Take a free port, then release it so nothing is listening there.
    let port = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("find a free port")
        .port();

    let output = burrow(&["send", "--port", &port.to_string(), "--path", "/health"]);

    assert!(!output.status.success());
    assert_eq!(stdout(&output), "");
    let message = stderr(&output);
    assert!(
        message.contains(&format!("127.0.0.1:{port}")),
        "stderr should name the address, got: {message}"
    );
    assert!(!message.contains("panicked"), "got a panic: {message}");
}

#[test]
fn rejects_an_invalid_port() {
    let output = burrow(&["send", "--port", "99999", "--path", "/health"]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("99999"));
}

const EMPTY: &str = "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";

#[tokio::test]
async fn the_app_receives_the_headers() {
    let (port, requests) = local_app(EMPTY);

    post(
        port,
        &[
            ("authorization", "Bearer abc"),
            ("content-type", "application/json"),
            ("x-tag", "one"),
            ("x-tag", "two"),
        ],
    )
    .await
    .expect("an answer");

    let head = received(&requests);
    assert_eq!(values(&head, "authorization"), ["Bearer abc"]);
    assert_eq!(values(&head, "content-type"), ["application/json"]);
    assert_eq!(values(&head, "x-tag"), ["one", "two"]);
}

/// The caller's `Host` and `Content-Length` are about another connection.
#[tokio::test]
async fn the_app_receives_its_own_host_and_the_real_length() {
    let (port, requests) = local_app(EMPTY);

    post(
        port,
        &[
            ("x-sent", "yes"),
            ("host", "example.com"),
            ("content-length", "999"),
            ("connection", "x-hop"),
            ("x-hop", "1"),
        ],
    )
    .await
    .expect("an answer");

    let head = received(&requests);
    assert_eq!(values(&head, "x-sent"), ["yes"]);
    assert_eq!(values(&head, "host"), [format!("127.0.0.1:{port}")]);
    assert_eq!(values(&head, "content-length"), ["2"]);
    assert!(values(&head, "x-hop").is_empty(), "{head:?}");
}

#[tokio::test]
async fn returns_the_headers_of_the_app() {
    let (port, _) = local_app(
        "HTTP/1.1 200 OK\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );

    let response = post(port, &[]).await.expect("an answer");

    assert_eq!(
        response.headers,
        headers(&[
            ("set-cookie", "a=1"),
            ("set-cookie", "b=2"),
            ("content-length", "0"),
        ])
    );
}

/// `é` is one byte in many old apps, which is not UTF-8. It must come out as that byte.
#[tokio::test]
async fn header_bytes_that_are_not_utf8_survive() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    let port = listener.local_addr().expect("local address").port();
    let (sender, requests) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept a connection");
        let mut request = vec![0; 4096];
        let length = stream.read(&mut request).expect("read the request");
        request.truncate(length);
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nx-name: caf\xe9\r\nConnection: close\r\n\r\n")
            .expect("write the response");
        let _ = sender.send(request);
    });

    let request = ForwardRequest {
        method: Method::GET,
        path: "/".parse().expect("a path"),
        headers: headers(&[("x-name", "caf\u{e9}")]),
        body: None,
    };
    let response = Forward::new(port)
        .expect("set up")
        .forward(request)
        .await
        .expect("an answer");

    assert_eq!(response.headers, headers(&[("x-name", "caf\u{e9}")]));
    let request = requests
        .recv_timeout(Duration::from_secs(5))
        .expect("the local app should receive a request");
    let sent = b"x-name: caf\xe9\r\n";
    assert!(request.windows(sent.len()).any(|bytes| bytes == sent));
}

/// Headers come from the network, so a bad one must be an error and never a crash.
#[tokio::test]
async fn refuses_a_header_that_is_not_valid() {
    for (name, value) in [
        ("", "x"),
        ("two words", "x"),
        ("x-lines", "a\r\nx-evil: 1"),
        ("x-snowman", "\u{2603}"),
    ] {
        // Nothing listens on port 1: a bad header must fail before any call is made.
        let error = post(1, &[(name, value)]).await.expect_err("refused");

        assert!(
            matches!(&error, ForwardError::InvalidHeader { name: found } if found == name),
            "{name:?}: {error:?}"
        );
    }
}
