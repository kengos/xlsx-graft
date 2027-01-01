//! `Data::read` from outside: what it reads, and every diagnostic of a
//! definitions.yml or a params.json that it does not, as whole JSON.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test binary: a panic is how a failing case reports"
)]

mod defaults;
mod documents;
mod exceeded;
mod hostile;
mod properties;
mod raised;
mod reads;
mod refused;
mod steps;

use serde_json::{Value, json};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_template::{Data, DataLimits, DataSource};

/// The result of reading the two documents under `limits`: the data, and the
/// diagnostics as the JSON a host prints, each without its `origin`.
fn read(definitions: Option<&[u8]>, params: &[u8], limits: &DataLimits) -> (Option<Data>, Value) {
    let mut diagnostics = Diagnostics::new();
    let source = DataSource {
        definitions,
        params,
    };
    let data = Data::read(source, limits, &mut diagnostics);
    (data, printed(diagnostics))
}

/// `diagnostics` as JSON, each without its `origin`.
fn printed(diagnostics: Diagnostics) -> Value {
    let mut records = serde_json::to_value(diagnostics.finish()).unwrap();
    for record in records.as_array_mut().unwrap() {
        record.as_object_mut().unwrap().remove("origin").unwrap();
    }
    records
}

/// The diagnostics of `definitions` that cannot be read, beside params that
/// can.
fn refused_definitions(definitions: &str, limits: &DataLimits) -> Value {
    let (data, diagnostics) = read(Some(definitions.as_bytes()), b"{}", limits);
    assert!(data.is_none(), "{diagnostics}");
    diagnostics
}

/// The diagnostics of `params` that cannot be read.
fn refused_params(params: &str, limits: &DataLimits) -> Value {
    let (data, diagnostics) = read(None, params.as_bytes(), limits);
    assert!(data.is_none(), "{diagnostics}");
    diagnostics
}

/// Asserts that `definitions` are read under `limits`, with no diagnostic.
fn admits_definitions(definitions: &str, limits: &DataLimits) {
    let (data, diagnostics) = read(Some(definitions.as_bytes()), b"{}", limits);
    assert_eq!(diagnostics, json!([]));
    assert!(data.unwrap().definitions().is_some());
}

/// Asserts that `params` are read under `limits`, with no diagnostic.
fn admits_params(params: &str, limits: &DataLimits) {
    let (data, diagnostics) = read(None, params.as_bytes(), limits);
    assert_eq!(diagnostics, json!([]));
    assert!(data.is_some());
}

/// Runs `test` on a thread with the stack that the deepest document takes in
/// a debug build; a test thread has less.
fn on_a_deep_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(docdefs::yaml::DEEP_DOCUMENT_STACK)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}
