//! Unit tests for `serve`: the shared conversation driver, the request and
//! response lines the suites build, and the transport failures here; the
//! handshake, the protocol errors, the reference pages' example calls, the
//! requests of MCP 2026-07-28, the choice of revision for a request, the
//! errors that differ by revision, the resource methods and the skill methods
//! in the submodules.

mod eras;
mod examples;
mod handshake;
mod modern;
mod protocol;
mod refusals;
mod resources;
mod skills;

use super::serve;
use crate::{Context, McpError};
use serde_json::{Value, json};
use std::io::{self, BufReader, Cursor, Read};
use xlsx_graft_core::version;

const PING: &str = r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#;

/// Runs one whole conversation over in-memory stdio; returns the parsed
/// response lines.
fn talk(input: &str) -> Vec<Value> {
    let mut out = Vec::new();
    serve(
        &mut Cursor::new(input.as_bytes()),
        &mut out,
        &Context::default(),
    )
    .unwrap();
    String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The `_meta` of a 2026-07-28 request.
fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

/// The one response to a request with id 1.
fn answer(method: &str, params: &Value) -> Value {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let mut responses = talk(&request.to_string());
    assert_eq!(responses.len(), 1);
    responses.remove(0)
}

/// The response line that carries `result`.
fn success(result: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "result": result })
}

/// The response line of the error with `code` and `message`.
fn failure(code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": code, "message": message } })
}

/// `result` with the keys every result of a 2026-07-28 request has.
fn complete(mut result: Value) -> Value {
    result["resultType"] = json!("complete");
    result["_meta"] = json!({
        "io.modelcontextprotocol/serverInfo": { "name": "xlsx-graft-mcp", "version": version() },
    });
    result
}

/// `result` as sent for a 2026-07-28 request when the result may be cached.
fn cached(result: Value) -> Value {
    let mut result = complete(result);
    result["ttlMs"] = json!(3_600_000);
    result["cacheScope"] = json!("public");
    result
}

/// The result of the `version` tool for a request without a revision.
fn version_result() -> Value {
    json!({
        "content": [{ "type": "text", "text": format!(r#"{{"version":"{}"}}"#, version()) }],
        "structuredContent": { "version": version() },
        "isError": false,
    })
}

#[test]
fn an_empty_stdin_ends_cleanly_with_nothing_written() {
    assert!(talk("").is_empty());
}

#[test]
fn a_stdout_that_refuses_a_response_ends_the_loop_with_an_io_error() {
    // A zero-length buffer takes no bytes, like a full disk.
    let mut full: &mut [u8] = &mut [];
    let err = serve(
        &mut Cursor::new(PING.as_bytes()),
        &mut full,
        &Context::default(),
    )
    .unwrap_err();
    assert!(matches!(err, McpError::Io(e) if e.kind() == io::ErrorKind::WriteZero));
}

#[test]
fn a_stdin_that_fails_ends_the_loop_with_an_io_error() {
    /// Fails every read.
    struct Broken;

    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }

    let mut out = Vec::new();
    let err = serve(&mut BufReader::new(Broken), &mut out, &Context::default()).unwrap_err();
    assert!(matches!(err, McpError::Io(e) if e.kind() == io::ErrorKind::ConnectionReset));
    assert!(out.is_empty());
}
