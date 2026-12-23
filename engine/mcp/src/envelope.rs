//! The keys a result carries beyond its body: none for a request without a
//! revision in `params._meta`; for a request with a revision, `resultType`, and
//! also `ttlMs` and `cacheScope` for a cacheable result.

use crate::era::Era;
use crate::methods::{Answer, Refusal};
use crate::rpc::{INVALID_PARAMS, RpcError};
use serde_json::Value;

/// How long a client may keep a cacheable result, in milliseconds (one
/// hour): what a cacheable result says changes only with the build.
const TTL_MS: u64 = 3_600_000;

/// The result or the error that is sent for `outcome`.
pub(crate) fn wrap(era: &Era, outcome: Result<Answer, Refusal>) -> Result<Value, RpcError> {
    match outcome {
        Ok(answer) => Ok(result(era, answer)),
        Err(Refusal::Error(error) | Refusal::ToolArguments(error)) => Err(error),
        Err(Refusal::ResourceNotFound) => Err(RpcError::new(INVALID_PARAMS, "resource not found")),
    }
}

/// The result of `answer` as sent: its body unchanged for a `Legacy` request;
/// for a `Modern` one, the body with `resultType` added and, when
/// `answer.cacheable`, `ttlMs` and `cacheScope` added too.
fn result(era: &Era, answer: Answer) -> Value {
    let mut body = answer.body;
    if let (Era::Modern, Some(result)) = (era, body.as_object_mut()) {
        result.insert("resultType".into(), "complete".into());
        if answer.cacheable {
            result.insert("ttlMs".into(), TTL_MS.into());
            result.insert("cacheScope".into(), "public".into());
        }
    }
    body
}
