//! Which headers travel through the tunnel, and which stay behind.

use burrow_protocol::{
    frame::Headers,
    headers::{clean_request, clean_response},
};

fn headers(list: &[(&str, &str)]) -> Headers {
    list.iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

#[test]
fn keeps_the_headers_meant_for_the_other_end() {
    let message = headers(&[
        ("authorization", "Bearer abc"),
        ("content-type", "application/json"),
        ("cookie", "a=1"),
        ("x-request-id", "42"),
    ]);

    assert_eq!(clean_request(message.clone()), message);
    assert_eq!(clean_response(message.clone()), message);
}

#[test]
fn keeps_a_repeated_name_in_order() {
    let message = headers(&[("set-cookie", "a=1"), ("set-cookie", "b=2")]);

    assert_eq!(clean_response(message.clone()), message);
}

#[test]
fn drops_the_headers_about_one_connection() {
    for name in [
        "Connection",
        "Keep-Alive",
        "Proxy-Authenticate",
        "Proxy-Authorization",
        "Proxy-Connection",
        "TE",
        "Trailer",
        "Transfer-Encoding",
        "Upgrade",
    ] {
        for name in [name.to_owned(), name.to_lowercase()] {
            let message = headers(&[(&name, "x"), ("accept", "*/*")]);
            let kept = headers(&[("accept", "*/*")]);

            assert_eq!(clean_request(message.clone()), kept, "{name}");
            assert_eq!(clean_response(message), kept, "{name}");
        }
    }
}

/// `Connection` can list more headers that are only for this connection.
#[test]
fn drops_the_headers_named_inside_connection() {
    let message = headers(&[
        ("x-hop", "1"),
        ("connection", "close, X-Hop"),
        ("connection", "x-other"),
        ("X-Other", "2"),
        ("x-mine", "3"),
    ]);
    let kept = headers(&[("x-mine", "3")]);

    assert_eq!(clean_request(message.clone()), kept);
    assert_eq!(clean_response(message), kept);
}

#[test]
fn drops_the_host_and_length_of_a_request() {
    let message = headers(&[
        ("Host", "example.com"),
        ("Content-Length", "5"),
        ("accept", "*/*"),
    ]);

    assert_eq!(clean_request(message), headers(&[("accept", "*/*")]));
}

/// The answer to a `HEAD` has a length but no body, so nobody could count it again.
#[test]
fn keeps_the_length_of_a_response() {
    let message = headers(&[("content-length", "5")]);

    assert_eq!(clean_response(message.clone()), message);
}
