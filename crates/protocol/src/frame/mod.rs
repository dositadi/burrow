//! How a request and its answer travel: in binary frames, so a body goes exactly as it is.
//!
//! | Bytes | Meaning |
//! |---|---|
//! | 1 | The kind of content |
//! | 8 | The request's id, highest byte first |
//! | the rest | The content |
//!
//! | Kind | Content | Sent by | Written as |
//! |---|---|---|---|
//! | 1 | [`Content::Request`] | server | JSON |
//! | 2 | [`Content::Response`] | client | JSON |
//! | 3 | [`Content::Body`] | both | raw bytes, at most [`MAX_BODY_PIECE`] |
//! | 4 | [`Content::End`] | both | nothing |
//! | 5 | [`Content::Failed`] | client | JSON |

use std::iter;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};

/// The most bytes one [`Content::Body`] may hold. A bigger body goes in several.
pub const MAX_BODY_PIECE: usize = 64 * 1024;

const REQUEST: u8 = 1;
const RESPONSE: u8 = 2;
const BODY: u8 = 3;
const END: u8 = 4;
const FAILED: u8 = 5;

/// Says which request a frame belongs to, because many share one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub u64);

/// Names and values, in order. A list and not a map, because a name may come twice.
///
/// A value may hold bytes that aren't UTF-8, and JSON can't. So each byte travels as the
/// character with the same number.
pub type Headers = Vec<(String, String)>;

/// One message about one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub id: RequestId,
    pub content: Content,
}

/// A request is `Request`, any number of `Body`, then `End`. Its answer is the same with
/// `Response`, or stops at any point with `Failed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Request(RequestHead),
    Response(ResponseHead),
    /// The next piece of the body.
    Body(Bytes),
    /// Nothing more comes.
    End,
    /// There is no answer from the app, or no more of it.
    Failed(Failure),
}

/// A request without its body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestHead {
    pub method: String,
    /// With the query, exactly as the caller sent it, such as `/users?page=2`.
    pub path: String,
    pub headers: Headers,
}

/// An answer without its body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponseHead {
    pub status: u16,
    pub headers: Headers,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    pub code: FailureCode,
    /// For people.
    pub message: String,
}

/// Why the client has no answer from the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureCode {
    AppUnreachable,
    AppTimeout,
}

/// Why some bytes are not a frame.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("the frame is too short")]
    TooShort,
    #[error("unknown kind of frame: {0}")]
    UnknownKind(u8),
    #[error("the frame's JSON is not valid")]
    InvalidJson(#[from] serde_json::Error),
    #[error("a piece of a body is over {MAX_BODY_PIECE} bytes")]
    BodyTooBig,
    #[error("an end frame must be empty")]
    EndNotEmpty,
}

impl Frame {
    /// The bytes to send.
    #[must_use]
    pub fn encode(&self) -> Bytes {
        let mut bytes = BytesMut::new();
        bytes.put_u8(self.content.kind());
        bytes.put_u64(self.id.0);

        match &self.content {
            Content::Request(head) => put_json(&mut bytes, head),
            Content::Response(head) => put_json(&mut bytes, head),
            Content::Body(piece) => bytes.extend_from_slice(piece),
            Content::End => {}
            Content::Failed(failure) => put_json(&mut bytes, failure),
        }
        bytes.freeze()
    }

    /// Reads a frame that came over the network, so it may hold anything.
    pub fn decode(mut bytes: Bytes) -> Result<Self, FrameError> {
        // Each `try_get` takes its bytes off the front, and what is left is the content.
        let kind = bytes.try_get_u8().map_err(|_| FrameError::TooShort)?;
        let id = bytes.try_get_u64().map_err(|_| FrameError::TooShort)?;

        let content = match kind {
            REQUEST => Content::Request(serde_json::from_slice(&bytes)?),
            RESPONSE => Content::Response(serde_json::from_slice(&bytes)?),
            BODY if bytes.len() > MAX_BODY_PIECE => return Err(FrameError::BodyTooBig),
            BODY => Content::Body(bytes),
            END if !bytes.is_empty() => return Err(FrameError::EndNotEmpty),
            END => Content::End,
            FAILED => Content::Failed(serde_json::from_slice(&bytes)?),
            unknown => return Err(FrameError::UnknownKind(unknown)),
        };
        Ok(Self {
            id: RequestId(id),
            content,
        })
    }
}

impl Content {
    fn kind(&self) -> u8 {
        match self {
            Self::Request(_) => REQUEST,
            Self::Response(_) => RESPONSE,
            Self::Body(_) => BODY,
            Self::End => END,
            Self::Failed(_) => FAILED,
        }
    }

    /// Cuts a body into [`Content::Body`] pieces of an allowed size. An empty body has none.
    pub fn body_pieces(mut body: Bytes) -> impl Iterator<Item = Self> {
        iter::from_fn(move || {
            if body.is_empty() {
                return None;
            }
            // Doesn't copy: every piece points into the same memory.
            let piece = body.split_to(body.len().min(MAX_BODY_PIECE));
            Some(Self::Body(piece))
        })
    }
}

fn put_json(bytes: &mut BytesMut, value: &impl Serialize) {
    serde_json::to_writer(bytes.writer(), value)
        .expect("text, numbers and lists are always valid JSON");
}
