# Burrow

A self-hosted tunnel that lets a teammate call the API running on your laptop.

> [!WARNING]
> Burrow is in early development. The tunnel doesn't work yet: `burrow` connects to the
> server and gets a public URL, but opening that URL gives a 404. See [Status](#status).

## Why

You're building an API on your laptop, and a teammate needs to try it. They can't reach
`localhost:8080` on your machine, and deploying every small change just to show it is slow.

A tunnel solves this. It gives your local app a public URL for as long as you need it.
Burrow is one you run on your own server, so your traffic doesn't pass through another
company's tunnel service.

## How it will work

```mermaid
sequenceDiagram
    participant T as Teammate
    participant S as burrow-server (public)
    participant C as burrow (your laptop)
    participant A as Your app (localhost:8080)

    C->>S: Opens a WebSocket
    S-->>C: Your public URL
    T->>S: GET /t/<tunnel-id>/users
    S->>C: Passes the request on
    C->>A: GET /users
    A-->>C: 200 OK
    C-->>S: Passes the response back
    S-->>T: 200 OK
```

Your laptop calls the server, never the other way round. That's why it works behind a home
router or an office firewall, with no ports to open.

## Try it

You need Rust 1.100 or newer.

```sh
git clone https://github.com/dositadi/burrow
cd burrow
```

Start any app on port 8080, for example:

```sh
python3 -m http.server 8080
```

Then, in another terminal, send it a request through Burrow:

```sh
cargo run --bin burrow -- send --port 8080 --path /
```

It prints the status, then the body exactly as the app sent it:

```
200 OK
<!DOCTYPE HTML>
...
```

Redirects are shown, not followed, and an error status such as 500 is printed like any other
response.

To open a tunnel, start the server:

```sh
cargo run --bin burrow-server -- --addr 127.0.0.1:7000
```

Then connect to it from another terminal:

```sh
cargo run --bin burrow -- connect --port 8080 --server ws://127.0.0.1:7000
```

It prints your public URL and stays connected until you press Ctrl+C:

```
Forwarding http://127.0.0.1:7000/t/k3x9q2mfa81zt0bw -> http://127.0.0.1:8080
```

The server has no sign-in or limits yet, so don't put it on the internet.

## Status

- [x] Send one request to a local app
- [x] Connect the command to the server over a WebSocket
- [ ] Carry one public request to your laptop and back (next)
- [ ] Handle many requests at once
- [ ] Timeouts, reconnecting, size limits and access tokens
- [ ] Deployment, a request log and replay

## Project layout

| Path | What it is |
|---|---|
| `crates/cli` | The `burrow` command you run on your laptop |
| `crates/protocol` | The messages the command and the server send each other |
| `crates/server` | `burrow-server`, the public side. So far it opens tunnels but doesn't send requests through them |
| `api/openapi.yaml` | The server's HTTP endpoints |

## Development

```sh
cargo test
cargo clippy --all-targets
cargo fmt --check
```
