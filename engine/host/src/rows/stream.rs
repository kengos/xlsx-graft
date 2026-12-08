//! The reading of a batch of rows from the bytes of its JSON, one row at a
//! time and with no `serde_json::Value`, so that the memory it takes does not
//! grow with the size of the batch: a row is read, checked and pushed before
//! the next is read.
//!
//! The bytes are read up to three times, each a pass of a serde visitor that
//! keeps only what it needs. `envelope.rs` finds what the object says about
//! its keys (the keys it has that it does not take, and for `columns` and
//! `rows` how many times each is written and whether the last is an array),
//! `columns.rs` reads the last `columns` and `walk.rs` the last `rows`, a key
//! that is written twice having the value written last, as it has in a
//! `Value`. The faults come in this order: the keys, `columns`, whether `rows`
//! is there and an array, then each row in the order of the document and, in
//! a row, in the order `row.rs` checks.

mod columns;
mod envelope;
mod visit;
mod walk;

use super::Lookups;
use super::error::{JsonAt, RowsJsonError, RowsJsonReason, RowsReadError, echo};
use envelope::Seen;
use xlsx_graft_write::Row;

/// Reads the batch `json`, an object that may have `columns` and must have
/// `rows`, and the keys `extra`, which are read and dropped, and pushes each
/// row to `push`. See [`read_rows`](super::read_rows), which has no `extra`.
pub(crate) fn read<E>(
    json: &[u8],
    extra: &[&str],
    lookups: &Lookups<'_>,
    last_row: u32,
    push: &mut dyn FnMut(&Row<'_>) -> Result<(), E>,
) -> Result<(), RowsReadError<E>> {
    let fault = |at, reason| RowsReadError::Json(RowsJsonError { at, reason });
    let envelope = envelope::scan(json, extra).map_err(RowsReadError::Json)?;
    if let Some(key) = &envelope.unknown {
        return Err(fault(JsonAt::Root, RowsJsonReason::UnknownKey(echo(key))));
    }
    let columns = match envelope.columns {
        Seen { count: 0, .. } => Vec::new(),
        Seen { array: false, .. } => {
            return Err(fault(JsonAt::Columns, RowsJsonReason::NotArray));
        }
        Seen { count, .. } => columns::read(json, count, lookups).map_err(RowsReadError::Json)?,
    };
    match envelope.rows {
        Seen { count: 0, .. } => Err(fault(JsonAt::Root, RowsJsonReason::MissingKey("rows"))),
        Seen { array: false, .. } => Err(fault(JsonAt::Root, RowsJsonReason::NotArray)),
        Seen { count, .. } => walk::read(json, count, &columns, lookups, last_row, push),
    }
}

/// The fault of the parser `error` reading the bytes.
fn syntax(error: serde_json::Error) -> RowsJsonError {
    RowsJsonError {
        at: JsonAt::Root,
        reason: RowsJsonReason::NotJson(error.column()),
    }
}
