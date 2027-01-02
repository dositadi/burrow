//! Checks responses against `api/openapi.yaml`.

use std::collections::BTreeSet;

use burrow_protocol::frame::{
    Content, Failure, FailureCode, Frame, RequestHead, RequestId, ResponseHead,
};
use serde_json::{Value, json};

use crate::{Response, Server};

const SPEC: &str = include_str!("../../../../api/openapi.yaml");

/// The official schema for `OpenAPI` 3.1 files, from
/// <https://spec.openapis.org/oas/3.1/schema/2022-10-07>. Kept here so tests work offline.
const OPENAPI_SCHEMA: &str = include_str!("openapi-3.1.schema.json");

pub fn load() -> Value {
    serde_yaml_ng::from_str(SPEC).expect("api/openapi.yaml should be valid YAML")
}

/// Checks a response from an endpoint in the spec: its status must be listed there, and
/// its body must fit the schema for that status.
#[track_caller]
pub fn check_response(method: &str, path: &str, response: &Response) {
    let spec = load();
    let status = response.status.to_string();
    let documented = &spec["paths"][path][method.to_lowercase()]["responses"][&status];
    assert!(
        documented.is_object(),
        "{method} {path} answered {status}, which is not in the spec"
    );
    check_json(
        &spec,
        &documented["content"]["application/json"]["schema"],
        response,
    );
}

/// Checks an error that belongs to no endpoint, such as an unknown path.
#[track_caller]
pub fn check_error(response: &Response) {
    check_json(
        &load(),
        &json!({"$ref": "#/components/schemas/Error"}),
        response,
    );
}

/// Checks a WebSocket message against a schema, such as `Welcome`.
#[track_caller]
pub fn check_message(schema: &str, message: &Value) {
    let schema = json!({"$ref": format!("#/components/schemas/{schema}")});
    assert_fits(&load(), &schema, message);
}

#[track_caller]
fn check_json(spec: &Value, schema: &Value, response: &Response) {
    assert_eq!(response.header("content-type"), Some("application/json"));
    assert_fits(spec, schema, &response.json());
}

/// `schema` may point into the spec with `$ref`.
#[track_caller]
fn assert_fits(spec: &Value, schema: &Value, value: &Value) {
    // References start with `#/components`, so the components must sit beside the schema.
    let schema = json!({"allOf": [schema], "components": spec["components"]});
    let validator = jsonschema::validator_for(&schema).expect("a valid schema");
    let errors: Vec<_> = validator
        .iter_errors(value)
        .map(|error| format!("{}: {error}", error.instance_path()))
        .collect();
    assert!(errors.is_empty(), "doesn't fit the schema: {errors:#?}");
}

#[test]
fn the_spec_is_valid_openapi() {
    let schema = serde_json::from_str(OPENAPI_SCHEMA).expect("valid JSON");
    assert_fits(&Value::Null, &schema, &load());
}

#[test]
fn the_examples_fit_their_schemas() {
    let spec = load();
    let mut checked = 0;

    for schema in spec["components"]["schemas"]
        .as_object()
        .expect("schemas")
        .values()
    {
        for example in schema["examples"].as_array().into_iter().flatten() {
            assert_fits(&spec, schema, example);
            checked += 1;
        }
    }

    for path in spec["paths"].as_object().expect("paths").values() {
        for operation in path.as_object().expect("operations").values() {
            for response in operation["responses"]
                .as_object()
                .expect("responses")
                .values()
            {
                let content = &response["content"]["application/json"];
                if content["example"].is_object() {
                    assert_fits(&spec, &content["schema"], &content["example"]);
                    checked += 1;
                }
            }
        }
    }

    assert!(checked > 0, "found no examples");
}

#[test]
fn the_server_and_the_spec_have_the_same_routes() {
    let server = Server::start();
    let in_server: BTreeSet<_> = burrow_server::paths()
        .flat_map(|path| {
            // No route accepts this method, so the answer lists the ones it does accept.
            let refusal = server.request("NOSUCHMETHOD", path);
            let allowed = refusal.header("allow").expect("an Allow header").to_owned();
            allowed
                .split(',')
                // Axum answers HEAD wherever there is a GET.
                .filter(|method| *method != "HEAD")
                .map(|method| format!("{method} {path}"))
                .collect::<Vec<_>>()
        })
        .collect();

    let spec = load();
    let in_spec: BTreeSet<_> = spec["paths"]
        .as_object()
        .expect("paths")
        .iter()
        .flat_map(|(path, operations)| {
            operations
                .as_object()
                .expect("operations")
                .keys()
                .map(move |method| format!("{} {path}", method.to_uppercase()))
        })
        .collect();

    assert_eq!(in_server, in_spec);
}

/// The JSON starts after the frame's kind and request id, which take 9 bytes.
#[test]
fn the_json_in_frames_fits_the_spec() {
    let headers = vec![("accept".to_owned(), "*/*".to_owned())];
    let mut frames = vec![
        (
            "TunnelRequest",
            Content::Request(RequestHead {
                method: "GET".to_owned(),
                path: "/users?page=2".to_owned(),
                headers: headers.clone(),
            }),
        ),
        (
            "TunnelResponse",
            Content::Response(ResponseHead {
                status: 200,
                headers,
            }),
        ),
    ];
    for code in [FailureCode::AppUnreachable, FailureCode::AppTimeout] {
        let message = "no".to_owned();
        frames.push(("TunnelFailure", Content::Failed(Failure { code, message })));
    }

    for (schema, content) in frames {
        let id = RequestId(1);
        let bytes = Frame { id, content }.encode();
        check_message(schema, &serde_json::from_slice(&bytes[9..]).expect("JSON"));
    }
}
