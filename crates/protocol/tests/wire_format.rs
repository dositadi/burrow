//! Pins the JSON that goes over the wire.
//!
//! If one of these tests has to change, older clients and servers stop understanding
//! the new ones, so `PROTOCOL_VERSION` must go up too.

use burrow_protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

/// Checks both directions: `message` becomes `wire`, and `wire` becomes `message`.
#[track_caller]
fn assert_wire<T>(message: &T, wire: &Value)
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(&serde_json::to_value(message).expect("serialize"), wire);
    assert_eq!(
        &serde_json::from_value::<T>(wire.clone()).expect("deserialize"),
        message
    );
}

/// Returns why `wire` was refused.
#[track_caller]
fn refusal<T: DeserializeOwned + std::fmt::Debug>(wire: Value) -> String {
    serde_json::from_value::<T>(wire)
        .expect_err("should be refused")
        .to_string()
}

#[test]
fn the_version_is_2() {
    assert_eq!(PROTOCOL_VERSION, 2);
}

#[test]
fn hello() {
    assert_wire(
        &ClientMessage::Hello { version: 2 },
        &json!({"type": "hello", "version": 2}),
    );
}

#[test]
fn welcome() {
    assert_wire(
        &ServerMessage::Welcome {
            tunnel_id: "k3x9q2mfa81zt0bw".to_owned(),
            public_url: "http://127.0.0.1:7000/t/k3x9q2mfa81zt0bw".to_owned(),
        },
        &json!({
            "type": "welcome",
            "tunnel_id": "k3x9q2mfa81zt0bw",
            "public_url": "http://127.0.0.1:7000/t/k3x9q2mfa81zt0bw",
        }),
    );
}

#[test]
fn error() {
    assert_wire(
        &ServerMessage::Error {
            message: "unsupported version".to_owned(),
        },
        &json!({"type": "error", "message": "unsupported version"}),
    );
}

#[test]
fn refuses_an_unknown_type() {
    let reason = refusal::<ClientMessage>(json!({"type": "goodbye"}));
    assert!(reason.contains("unknown variant `goodbye`"), "{reason}");
}

#[test]
fn refuses_a_missing_field() {
    let reason = refusal::<ClientMessage>(json!({"type": "hello"}));
    assert!(reason.contains("missing field `version`"), "{reason}");
}

#[test]
fn a_client_message_refuses_unknown_fields() {
    let reason = refusal::<ClientMessage>(json!({"type": "hello", "version": 2, "extra": true}));
    assert!(reason.contains("unknown field `extra`"), "{reason}");
}

#[test]
fn a_server_message_refuses_unknown_fields() {
    let reason = refusal::<ServerMessage>(json!({"type": "error", "message": "no", "extra": true}));
    assert!(reason.contains("unknown field `extra`"), "{reason}");
}
