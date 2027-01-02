//! Stage 1: `burrow send --port <PORT> --path <PATH>` calls a local app and prints its response.

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    process::{Command, Output},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

/// Starts an app that answers one request with `response`.
/// Returns its port and a channel that receives the request line.
fn local_app(response: &'static str) -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    let port = listener.local_addr().expect("local address").port();
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept a connection");
        let mut lines = BufReader::new(stream.try_clone().expect("clone the stream")).lines();
        let request_line = lines.next().expect("a request line").expect("valid text");
        // Read the headers to the end, so closing the socket doesn't reset it.
        while lines
            .next()
            .is_some_and(|line| line.is_ok_and(|l| !l.is_empty()))
        {}
        stream
            .write_all(response.as_bytes())
            .expect("write the response");
        // The test may have finished already; that's fine.
        let _ = sender.send(request_line);
    });

    (port, receiver)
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

    let request_line = requests
        .recv_timeout(Duration::from_secs(5))
        .expect("the local app should receive a request");
    assert_eq!(request_line, "GET /users?page=2&sort=name HTTP/1.1");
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
