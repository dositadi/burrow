//! `burrow connect` against a fake server. Messages are written as plain JSON, not as
//! `burrow-protocol` types, to check what really goes over the wire.

use std::{
    io::{BufRead, BufReader},
    net::{TcpListener, TcpStream},
    process::{Child, Command, Output, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use tungstenite::{
    Message, WebSocket,
    handshake::server::{Request, Response},
};

const WELCOME: &str = r#"{"type":"welcome","tunnel_id":"k3x9q2mfa81zt0bw","public_url":"http://example.com/t/k3x9q2mfa81zt0bw"}"#;
const FORWARDING: &str =
    "Forwarding http://example.com/t/k3x9q2mfa81zt0bw -> http://127.0.0.1:3000";

/// One client, as the fake server sees it.
struct Client {
    socket: WebSocket<TcpStream>,
    path: String,
}

impl Client {
    fn accept(listener: &TcpListener) -> Self {
        let (stream, _) = listener.accept().expect("accept a connection");
        // A test that waits for a message that never comes should fail, not hang.
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set a time limit");

        let mut path = String::new();
        let socket = tungstenite::accept_hdr(stream, |request: &Request, response: Response| {
            path = request.uri().to_string();
            Ok(response)
        })
        .expect("upgrade");
        Self { socket, path }
    }

    fn read(&mut self) -> Message {
        self.socket.read().expect("a message")
    }

    fn send(&mut self, message: impl Into<Message>) {
        self.socket.send(message.into()).expect("send");
    }
}

/// Runs `client` with the first client that connects. Returns the server's address, and a
/// channel that receives what `client` returned.
fn server<T: Send + 'static>(
    client: impl FnOnce(Client) -> T + Send + 'static,
) -> (String, Receiver<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    let address = listener.local_addr().expect("local address").to_string();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        // Most tests don't wait for the result; that's fine.
        let _ = sender.send(client(Client::accept(&listener)));
    });
    (address, receiver)
}

/// Has a time limit, so a client that never connects fails the test instead of hanging it.
#[track_caller]
fn result<T>(server: &Receiver<T>) -> T {
    server
        .recv_timeout(Duration::from_secs(5))
        .expect("the server should finish")
}

fn connect(address: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_burrow"));
    command.args(["connect", "--port", "3000", "--server"]);
    command.arg(format!("ws://{address}"));
    command
}

/// Runs `burrow connect` until it ends by itself.
fn run(address: &str) -> Output {
    connect(address).output().expect("run burrow")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A `burrow connect` that keeps running. Stopped at the end of the test.
struct Running(Child);

impl Running {
    fn start(address: &str) -> Self {
        let child = connect(address)
            .stdout(Stdio::piped())
            .spawn()
            .expect("run burrow");
        Self(child)
    }

    fn first_line(&mut self) -> String {
        let stdout = self.0.stdout.take().expect("piped stdout");
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line).expect("a line");
        line.trim_end().to_owned()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Checks that `burrow` failed cleanly, and that its message contains `reason`.
#[track_caller]
fn assert_failed(output: &Output, reason: &str) {
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(message.contains(reason), "got: {message}");
    assert!(!message.contains("panicked"), "got a panic: {message}");
}

#[test]
fn says_hello_on_the_connect_path() {
    let (address, server) = server(|mut client| (client.path.clone(), client.read()));

    run(&address);

    let (path, hello) = result(&server);
    assert_eq!(path, "/connect");
    assert_eq!(hello, Message::from(r#"{"type":"hello","version":2}"#));
}

/// The ping comes after the line was printed, so only a client that stayed can answer it.
#[test]
fn prints_the_public_url_and_stays_connected() {
    let (printed, wait_until_printed) = mpsc::channel();
    let (address, server) = server(move |mut client| {
        client.read();
        client.send(WELCOME);
        wait_until_printed
            .recv_timeout(Duration::from_secs(5))
            .expect("burrow should print a line");
        client.send(Message::Ping("still there?".into()));
        client.read()
    });

    let mut burrow = Running::start(&address);
    let line = burrow.first_line();
    printed.send(()).expect("server is waiting");

    assert_eq!(line, FORWARDING);
    let answer = result(&server);
    assert_eq!(answer, Message::Pong("still there?".into()));
}

#[test]
fn shows_why_the_server_refused() {
    let (address, _server) = server(|mut client| {
        client.read();
        client.send(r#"{"type":"error","message":"Protocol version 2 is not supported."}"#);
    });

    let output = run(&address);

    assert_failed(&output, "Protocol version 2 is not supported.");
    assert_eq!(stdout(&output), "");
}

#[test]
fn says_which_server_could_not_be_reached() {
    // Take a free port, then release it so nothing is listening there.
    let address = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("find a free port")
        .to_string();

    let output = run(&address);

    assert_failed(&output, &format!("could not connect to ws://{address}"));
}

#[test]
fn fails_when_the_server_goes_away() {
    let (address, _server) = server(|mut client| {
        client.read();
        client.send(WELCOME);
        // Dropped without a close message, as when the server crashes.
    });

    let output = run(&address);

    assert_eq!(stdout(&output).trim_end(), FORWARDING);
    assert_failed(&output, "lost the connection to the server");
}

#[test]
fn fails_when_the_server_closes_the_tunnel() {
    let (address, _server) = server(|mut client| {
        client.read();
        client.send(WELCOME);
        client.send(Message::Close(None));
        // Wait for the client's answer, so the close is a clean one.
        let _ = client.socket.read();
    });

    let output = run(&address);

    assert_failed(&output, "lost the connection to the server");
}

#[test]
fn fails_when_the_answer_makes_no_sense() {
    for answer in [
        Message::from("hi"),
        Message::from(r#"{"type":"surprise"}"#),
        Message::from(vec![1, 2, 3]),
    ] {
        let (address, _server) = server(move |mut client| {
            client.read();
            client.send(answer);
        });

        let output = run(&address);

        assert_failed(
            &output,
            "the server sent a message burrow doesn't understand",
        );
        assert_eq!(stdout(&output), "");
    }
}
