//! The commands `burrow` has, and what it says when one is used wrongly.

use std::process::{Command, Output};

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
fn needs_a_command() {
    let output = burrow(&[]);

    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("send"), "got: {message}");
    assert!(message.contains("connect"), "got: {message}");
}

#[test]
fn version_names_the_command_not_the_package() {
    let output = burrow(&["--version"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output).trim_end(),
        concat!("burrow ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn connect_refuses_an_address_that_is_not_ws() {
    let output = burrow(&[
        "connect",
        "--port",
        "3000",
        "--server",
        "http://127.0.0.1:7000",
    ]);

    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("http://127.0.0.1:7000"), "got: {message}");
    assert!(message.contains("must start with ws://"), "got: {message}");
}

/// It must not look as if a tunnel was opened.
#[test]
fn connect_says_that_it_is_not_ready_yet() {
    let output = burrow(&[
        "connect",
        "--port",
        "3000",
        "--server",
        "ws://127.0.0.1:7000",
    ]);

    assert!(!output.status.success());
    assert_eq!(stdout(&output), "");
    let message = stderr(&output);
    assert!(message.contains("not ready yet"), "got: {message}");
}
