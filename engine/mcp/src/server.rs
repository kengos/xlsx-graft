//! The dispatch loop: reading each request, and which JSON-RPC error each bad
//! request gets.

use crate::rpc::{
    Frame, INVALID_REQUEST, PARSE_ERROR, RpcError, error_response, read_frame, result_response,
    write_frame,
};
use crate::{Context, McpError, envelope, era, methods};
use serde_json::Value;
use std::io::{BufRead, Write};

/// Answers newline-delimited JSON-RPC requests from `reader` on `writer`
/// until `reader` ends, running every tool under `context`.
///
/// A malformed, unknown or failing request is answered with a JSON-RPC error
/// and the loop goes on. A notification (a request with a method but no `id`)
/// is never answered.
///
/// # Errors
///
/// [`McpError::Io`] when `reader` cannot be read or `writer` refuses a
/// response.
pub fn serve<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    context: &Context,
) -> Result<(), McpError> {
    loop {
        match read_frame(reader)? {
            Frame::Eof => return Ok(()),
            Frame::Oversized => {
                // Says MAX_LINE in words: change the two together.
                let error = RpcError::new(PARSE_ERROR, "request line exceeds the 1 MiB cap");
                write_frame(writer, &error_response(Value::Null, &error))?;
            }
            Frame::Line(line) => {
                if line.trim().is_empty() {
                    continue;
                }
                if let Some(response) = handle_line(&line, context) {
                    write_frame(writer, &response)?;
                }
            }
        }
    }
}

/// Parses one line and dispatches it; `None` means nothing to send (a
/// notification, which is never answered, not even with an error).
fn handle_line(line: &str, context: &Context) -> Option<Value> {
    let message: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => {
            let error = RpcError::new(PARSE_ERROR, format!("invalid JSON: {err}"));
            return Some(error_response(Value::Null, &error));
        }
    };
    let Value::Object(request) = message else {
        let error = RpcError::new(INVALID_REQUEST, "expected a JSON-RPC request object");
        return Some(error_response(Value::Null, &error));
    };
    // MCP allows a string or an integer; any other id is echoed back as it
    // came rather than refused, since echoing it harms nothing here.
    let id = request.get("id").cloned();
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        // Not a request, so not a notification either: answered even without
        // an id, with `id: null` (JSON-RPC 2.0 § 5). A client's response
        // (an id with `result` or `error`) lands here too; this server sends
        // no requests, so a client has none to answer. Decide how to take
        // them when a server-to-client request (sampling, elicitation) lands.
        let error = RpcError::new(INVALID_REQUEST, "missing or non-string method");
        return Some(error_response(id.unwrap_or(Value::Null), &error));
    };
    // No id: a notification. Nothing here acts on one, and none is answered.
    let id = id?;
    let params = request.get("params").unwrap_or(&Value::Null);
    Some(match dispatch(method, params, context) {
        Ok(result) => result_response(id, result),
        Err(error) => error_response(id, &error),
    })
}

/// Routes a request to its method and adds the keys a `Legacy` or a `Modern`
/// request (`era::of`) gets (`envelope::wrap`).
fn dispatch(method: &str, params: &Value, context: &Context) -> Result<Value, RpcError> {
    let era = era::of(params)?;
    let answer = methods::answer(method, params, &era, context)?;
    Ok(envelope::wrap(&era, answer))
}

#[cfg(test)]
mod tests;
