//! Pins the bytes of a request and its answer on the wire.
//!
//! As in `wire_format.rs`: if one of these has to change, `PROTOCOL_VERSION` must go up.

use burrow_protocol::frame::{
    Content, Failure, FailureCode, Frame, FrameError, MAX_BODY_PIECE, RequestHead, RequestId,
    ResponseHead,
};
use bytes::Bytes;

/// The start of every frame here: its kind, then request 258, which is 1 * 256 + 2. Two
/// different bytes show that the order is right.
fn wire(kind: u8, content: impl AsRef<[u8]>) -> Bytes {
    [&[kind, 0, 0, 0, 0, 0, 0, 1, 2], content.as_ref()]
        .concat()
        .into()
}

/// Checks both directions: the frame becomes `wire`, and `wire` becomes the frame.
#[track_caller]
fn assert_wire(content: Content, wire: &Bytes) {
    let frame = Frame {
        id: RequestId(258),
        content,
    };
    assert_eq!(&frame.encode(), wire);
    assert_eq!(Frame::decode(wire.clone()).expect("decode"), frame);
}

#[track_caller]
fn refusal(wire: impl Into<Bytes>) -> FrameError {
    Frame::decode(wire.into()).expect_err("should be refused")
}

fn header(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

#[test]
fn request() {
    assert_wire(
        Content::Request(RequestHead {
            method: "GET".to_owned(),
            path: "/users?page=2".to_owned(),
            headers: vec![header("accept", "*/*")],
        }),
        &wire(
            1,
            r#"{"method":"GET","path":"/users?page=2","headers":[["accept","*/*"]]}"#,
        ),
    );
}

/// A name may come twice, and the order matters, so headers are a list and not a map.
#[test]
fn response_with_a_repeated_header() {
    assert_wire(
        Content::Response(ResponseHead {
            status: 200,
            headers: vec![header("set-cookie", "a=1"), header("set-cookie", "b=2")],
        }),
        &wire(
            2,
            r#"{"status":200,"headers":[["set-cookie","a=1"],["set-cookie","b=2"]]}"#,
        ),
    );
}

/// 255 is never valid in UTF-8 text, so this fails if a body is ever treated as text.
#[test]
fn body() {
    assert_wire(
        Content::Body(Bytes::from_static(&[0, 255, 10])),
        &wire(3, [0, 255, 10]),
    );
}

#[test]
fn end() {
    assert_wire(Content::End, &wire(4, []));
}

#[test]
fn failed() {
    for (code, name) in [
        (FailureCode::AppUnreachable, "app_unreachable"),
        (FailureCode::AppTimeout, "app_timeout"),
    ] {
        assert_wire(
            Content::Failed(Failure {
                code,
                message: "no".to_owned(),
            }),
            &wire(5, format!(r#"{{"code":"{name}","message":"no"}}"#)),
        );
    }
}

/// These bytes come from the network, so a short frame must be an error, not a panic.
#[test]
fn refuses_a_frame_that_is_cut_short() {
    let whole = wire(4, []);
    for length in 0..whole.len() {
        let error = refusal(whole.slice(..length));
        assert!(matches!(error, FrameError::TooShort), "{length}: {error:?}");
    }
}

#[test]
fn refuses_an_unknown_kind() {
    for kind in [0, 6, 255] {
        let error = refusal(wire(kind, []));
        assert!(
            matches!(error, FrameError::UnknownKind(k) if k == kind),
            "{kind}: {error:?}"
        );
    }
}

#[test]
fn refuses_json_that_does_not_fit() {
    for (kind, json) in [
        (1, ""),
        (1, "{}"),
        (1, r#"{"method":"GET","path":"/","headers":[],"extra":1}"#),
        (2, r#"{"status":"ok","headers":[]}"#),
        (5, r#"{"code":"oops","message":"no"}"#),
    ] {
        let error = refusal(wire(kind, json));
        assert!(
            matches!(error, FrameError::InvalidJson(_)),
            "{json}: {error:?}"
        );
    }
}

#[test]
fn refuses_an_end_with_something_in_it() {
    let error = refusal(wire(4, [1]));
    assert!(matches!(error, FrameError::EndNotEmpty), "{error:?}");
}

#[test]
fn refuses_a_body_piece_that_is_too_big() {
    let biggest = vec![7; MAX_BODY_PIECE];
    assert!(Frame::decode(wire(3, &biggest)).is_ok());

    let error = refusal(wire(3, vec![7; MAX_BODY_PIECE + 1]));
    assert!(matches!(error, FrameError::BodyTooBig), "{error:?}");
}

#[test]
fn splits_a_body_into_pieces_that_are_not_too_big() {
    let pieces = |length: usize| -> Vec<usize> {
        let body = Bytes::from(vec![7; length]);
        Content::body_pieces(body)
            .map(|piece| match piece {
                Content::Body(bytes) => bytes.len(),
                other => panic!("not a body: {other:?}"),
            })
            .collect()
    };

    assert_eq!(pieces(0), [0; 0]);
    assert_eq!(pieces(1), [1]);
    assert_eq!(pieces(MAX_BODY_PIECE), [MAX_BODY_PIECE]);
    assert_eq!(pieces(MAX_BODY_PIECE + 1), [MAX_BODY_PIECE, 1]);
}

#[test]
fn the_pieces_of_a_body_are_in_order() {
    let body: Bytes = (0..=255).cycle().take(MAX_BODY_PIECE * 2 + 5).collect();

    let joined: Vec<u8> = Content::body_pieces(body.clone())
        .flat_map(|piece| match piece {
            Content::Body(bytes) => bytes,
            other => panic!("not a body: {other:?}"),
        })
        .collect();

    assert_eq!(joined, body);
}
