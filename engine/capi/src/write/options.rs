//! The options of a write handle: an object of the key `policy`, read the way
//! a verify request is.

use crate::status::XLSX_GRAFT_ERR_INVALID_ARG;
use serde_json::Value;
use xlsx_graft_host::MAX_REQUEST_BYTES;

/// The policy `options` holds, `None` when it gives none: `options` empty or
/// only white space, `null`, or an object with no `policy` or a `null` one.
///
/// # Errors
///
/// [`XLSX_GRAFT_ERR_INVALID_ARG`] when `options` is larger than
/// [`MAX_REQUEST_BYTES`], is not JSON, is not an object, or has a key other
/// than `policy`. What the policy holds is not checked here: a fault of it is
/// the session's result.
pub(super) fn policy(options: &[u8]) -> Result<Option<Value>, i32> {
    if options.len() > MAX_REQUEST_BYTES {
        return Err(XLSX_GRAFT_ERR_INVALID_ARG);
    }
    if options.iter().all(u8::is_ascii_whitespace) {
        return Ok(None);
    }
    let value: Value = serde_json::from_slice(options).map_err(|_| XLSX_GRAFT_ERR_INVALID_ARG)?;
    let mut map = match value {
        Value::Object(map) => map,
        Value::Null => return Ok(None),
        _ => return Err(XLSX_GRAFT_ERR_INVALID_ARG),
    };
    if map.keys().any(|key| key != "policy") {
        return Err(XLSX_GRAFT_ERR_INVALID_ARG);
    }
    Ok(map.remove("policy").filter(|policy| !policy.is_null()))
}

#[cfg(test)]
mod tests;
