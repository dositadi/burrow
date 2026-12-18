# Stage 1: forward one request

**Goal:** `burrow --port 8080 --path /health` calls `http://127.0.0.1:8080/health` and prints the status, then the body:

```
200 OK
hello
```

Write your code in two files:

- `crates/cli/src/main.rs`: reads the arguments and prints the result
- `crates/cli/src/forward.rs`: sends the request and returns the response (add `mod forward;` to `main.rs`)

The tests are in `crates/cli/tests/forward.rs`.

## Steps

### 1. Add the crates

```sh
cargo add -p burrow-tunnel anyhow
cargo add -p burrow-tunnel clap --features derive
cargo add -p burrow-tunnel tokio --features macros,rt-multi-thread
cargo add -p burrow-tunnel reqwest --no-default-features
```

- `anyhow`: errors with extra context
- `clap`: reads the command-line arguments
- `tokio`: runs async code
- `reqwest`: sends HTTP requests. No TLS here, because the local app is plain HTTP

### 2. Read the arguments

- [ ] Make a struct that derives `clap::Parser`, with a port and a path, used as flags: `--port 8080 --path /health`.
- [ ] Make the port a `u16`, not a `String` or `u32`. Ports go from 0 to 65535, and so does `u16`, so `clap` rejects `99999` with an error before your code runs.

Passes: `rejects_an_invalid_port`

### 3. Make `main` async

- [ ] Use `#[tokio::main]` and return `anyhow::Result<()>`, so you can use `?`.

### 4. Send the request

- [ ] Build the URL from the port and path, and send a GET request.
- [ ] Print the status on the first line, then the body.
- [ ] Treat a 500 from the app as a success: Burrow did its job.

Passes: `prints_the_status_then_the_body`, `sends_the_path_and_query_unchanged`, `an_error_status_from_the_app_is_not_a_burrow_failure`

### 5. Don't follow redirects

- [ ] `reqwest` follows redirects by default. Turn that off with `reqwest::Client::builder()`.

Passes: `returns_a_redirect_instead_of_following_it`

### 6. Give a clear error when the app isn't running

- [ ] Use `anyhow::Context` to add `127.0.0.1:<port>` to the error.
- [ ] Print nothing on stdout, and don't `unwrap`.

Passes: `says_which_address_failed_when_the_app_is_not_running`

### 7. Two things the tests don't check yet

- [ ] What happens if the app never answers? Add a timeout.
- [ ] What happens if the body is an image? Write it as bytes, not text.

## Check your work

```sh
cargo test
cargo test rejects_an_invalid_port   # one test
cargo clippy --all-targets
cargo fmt
```

Try it for real: run `python3 -m http.server 8080` in another terminal, then `cargo run -- --port 8080 --path /`.

## Before stage 2

Answer these in your own words:

1. Why must a tunnel not follow redirects itself?
2. Why is a 500 from the app not a Burrow error?

Then commit and ask for a review.
