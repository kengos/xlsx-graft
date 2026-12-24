//! Unit tests for `wrap`: the `_meta` that a method's result already has,
//! which no method of this server sends today.

use super::wrap;
use crate::era::Era;
use crate::methods::Answer;
use serde_json::{Value, json};
use xlsx_graft_core::version;

/// What `wrap` sends to a 2026-07-28 request for a result of `body` that may
/// not be cached.
fn sent(body: Value) -> Value {
    let answer = Answer {
        body,
        cacheable: false,
    };
    wrap(&Era::Modern, Ok(answer)).unwrap()
}

#[test]
fn the_keys_of_a_meta_object_are_kept_beside_the_server_info() {
    assert_eq!(
        sent(json!({ "_meta": { "x": 1 } })),
        json!({
            "resultType": "complete",
            "_meta": {
                "x": 1,
                "io.modelcontextprotocol/serverInfo": {
                    "name": "xlsx-graft-mcp",
                    "version": version(),
                },
            },
        })
    );
}

#[test]
fn a_meta_that_is_not_an_object_is_replaced_by_one_with_the_server_info() {
    assert_eq!(
        sent(json!({ "_meta": 3 })),
        json!({
            "resultType": "complete",
            "_meta": {
                "io.modelcontextprotocol/serverInfo": {
                    "name": "xlsx-graft-mcp",
                    "version": version(),
                },
            },
        })
    );
}
