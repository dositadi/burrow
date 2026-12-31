---
project: Burrow
tags: [project, steps]
created: 2026-12-24
updated: 2026-12-31
status: current
---

# Burrow Slice 2 Steps: connect

Back to [[Burrow Steps]] · design and wire format: [[Burrow Stage 2]] · next: [[Burrow Slice 3 Steps]]

**Goal:** the server runs, and `burrow connect` opens a tunnel and prints its URL. No requests go through yet.

```
$ burrow-server --addr 127.0.0.1:7000
Listening on http://127.0.0.1:7000

$ burrow connect --port 8080 --server ws://127.0.0.1:7000
Forwarding http://127.0.0.1:7000/t/k3x9q2mf -> http://127.0.0.1:8080
```

**You will learn:** workspaces, serde enums, axum, WebSockets, shared state between tasks.

## Steps

### - [ ] 2.1 Clean up slice 1
**Do**, in `crates/cli/src/forward/mod.rs`:
- Delete the `#[must_use]` on `Forward::new`. `Result` already has it.
- Add `.no_proxy()` to the client builder. This is a real bug, reproduced on 2026-12-24: with `http_proxy` set, `burrow` sends the request to the proxy and fails to reach your own app.

**Done when:** clippy shows no warnings, and this works while an app runs on 8080:
```sh
http_proxy=http://127.0.0.1:1 cargo run -- --port 8080 --path /
```
**Watch out:** the slice 1 tests set `NO_PROXY`, so they can't catch this. Claude adds a test in 2.2.

### - [ ] 2.2 Tests and skeletons (Claude)
**Do:** rebuild the 24 tests that were lost, the empty `protocol` and `server` crates, the spec tests, a proxy test, and CI (tests, clippy, format).
**Done when:** the workspace builds, slice 1's tests pass and the new ones fail for the right reason. They are checked against a throwaway solution first.
**Asked for by you:** say "2.1 done" and Claude starts this.

### - [ ] 2.3 Define the messages
**Split:** you write `ClientMessage` with its serde attributes; Claude corrects it and writes `ServerMessage`.

**Do**, in `crates/protocol/src/lib.rs`:
- `pub const PROTOCOL_VERSION: u32 = 1;`
- `enum ClientMessage` with `Hello { version }`
- `enum ServerMessage` with `Welcome { tunnel_id, public_url }` and `Error { message }`
- Derive `Serialize`, `Deserialize`, `Debug`, `Clone`, `PartialEq`, `Eq`. Use serde attributes for a `"type"` tag, snake_case names, and refusing unknown fields.

**Done when:** `cargo test -p burrow-protocol` passes.
**Think about:** why two enums and not one? The compiler then stops the server from sending a `Hello`.
**Watch out:** this crate must never depend on axum, tokio or reqwest.

### - [ ] 2.4 Start the server
**Do**, in `crates/server`:
- `args`: a `clap` struct with `--addr`, typed as `SocketAddr`, so a bad address is refused for you
- `lib.rs`: `pub fn router() -> Router`
- `main.rs`: bind a `tokio::net::TcpListener`, print `Listening on http://<addr>`, then `axum::serve`
- `GET /health` answers `{"status":"ok"}`

**Done when:** the health and bad `--addr` tests pass, and `curl -i http://127.0.0.1:7000/health` shows 200.
**Watch out:** print `listener.local_addr()`, not the argument. With port 0 the system picks the port, and the tests rely on reading it.

### - [ ] 2.5 Give every error the same body
**Split:** you write `ApiError` with `NotFound`, its `IntoResponse` and the `fallback`; Claude adds the other variants and the 405 fallback.

**Do**, in `crates/server/src/error.rs`:
- An `ApiError` enum with `NotFound`, `MethodNotAllowed`, `InvalidUpgrade`, `UpgradeRequired`
- Implement `IntoResponse`: the right status, and `{"error":{"code":"...","message":"..."}}`
- Use it for unknown paths (`fallback`) and wrong methods (`method_not_allowed_fallback`)

**Done when:** `curl -i` on `/nope` gives a JSON 404, and `curl -i -X POST` on `/health` gives a JSON 405.
**Check against:** `api/openapi.yaml`, the `Error` schema.

### - [ ] 2.6 Accept a WebSocket
**Do:**
- Turn on axum's `ws` feature and add `GET /connect` with the `WebSocketUpgrade` extractor.
- Take it as `Result<WebSocketUpgrade, WebSocketUpgradeRejection>` and turn a rejection into your `ApiError`: 426 becomes `upgrade_required`, the rest `invalid_upgrade`.
- `on_upgrade` hands the socket to your own `async fn`.

**Done when:** `curl -i http://127.0.0.1:7000/connect` gives a JSON 400.
**Watch out:** without the `Result`, axum answers with plain text and the spec test fails.

### - [ ] 2.7 Do the handshake
**Do:**
- Read the first message. It must be a text frame holding a valid `Hello`.
- Wrong version or anything else: send `Error`, close, return.
- Good: create the tunnel (2.8) and send `Welcome`.
- Then keep reading until the socket closes. Ignore messages for now.
- Write it as a function returning `Result<_, HandshakeError>`, so the happy path stays flat.

**Done when:** the welcome, wrong version, no hello and "survives a bad client" tests pass.
**Watch out:** no `unwrap` on anything the client sent. One bad client must not affect the others.

### - [ ] 2.8 Track open tunnels
**Do:**
- `TunnelId(String)`: 16 random characters from `a-z0-9`. The id is what keeps strangers out for now, so it must be impossible to guess.
- A `Tunnels` registry, shared through axum's `State`: `Arc<Mutex<HashMap<TunnelId, ...>>>`.
- Add on welcome, remove when the connection ends **however** it ends.

**Done when:** the id format and unique id tests pass.
**Think about:** use `std::sync::Mutex` here, not Tokio's. The lock is held for an instant and never across an `.await`.
**Hint:** a small guard struct that removes the id in `Drop` covers every exit path.

### - [ ] 2.9 Give the CLI subcommands
**Split:** you write the subcommand enum with `send`; Claude adds `connect`'s arguments and `ServerUrl`.

**Do**, in `crates/cli/src/args`:
- `burrow send --port --path` does what slice 1 did
- `burrow connect --port --server`
- `ServerUrl`, a checked type like your `Path`: only `ws://` is accepted. `wss://` comes in slice 6.

**Done when:** the slice 1 tests pass again (they now use `send`), and so do the "needs a subcommand" and "non-`ws://` URL" tests.
**Also:** update the `run` recipe in the `justfile`, which will be missing `send`.

### - [ ] 2.10 Connect from the CLI
**Split:** Claude writes `ConnectError`; you write the connection itself.

**Do**, in `crates/cli/src/connect/mod.rs`:
- `ConnectError`, a `thiserror` enum: server not reachable (with its address), refused (with the server's message), connection lost, unexpected message
- Connect to `<server>/connect` with `tokio-tungstenite`, send `Hello`, wait for the answer
- On `Welcome`, print the `Forwarding ...` line and flush stdout
- Stay connected until the server goes away, then exit with an error

**Done when:** all of `cargo test -p burrow-tunnel` passes.
**Watch out:** stdout is buffered when it isn't a terminal. Without the flush, the tests wait forever for the line.

### - [ ] 2.11 Try it, review, commit
**Do:** run the server and the CLI in two terminals. Stop the server: the CLI must say so. Start two CLIs: they must get different URLs.
**Answer in your own words:**
1. Why does the laptop call the server, and not the other way round?
2. Why does the protocol have a version number before it does anything useful?

**Done when:** every test passes, clippy and format are clean, Claude has reviewed, and you've committed.