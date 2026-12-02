//! What a fault of the JSON of rows or of a cell ([`RowsJsonError`]) is as an
//! `op_invalid`: the reason, the place in the op as a JSON Pointer, and the
//! hint.

use super::fields::{OpFault, token};
use crate::rows::{JsonAt, RowsJsonError, RowsJsonReason};
use serde_json::Value;
use xlsx_graft_diagnostics::OpReason;

/// The fault of the batch `batch`, the JSON of a `rows` op without its `op`
/// and `sheet`, that `error` says.
pub(super) fn of(error: &RowsJsonError, batch: &Value) -> OpFault {
    let form = match error.at {
        JsonAt::Cell {
            row_index,
            cell_index,
            ..
        } => form_of(
            cell(batch, row_index, cell_index),
            column(batch, cell_index),
        ),
        _ => "",
    };
    let (reason, hint) = describe(&error.reason, form);
    OpFault::at(reason, &pointer(error, batch), &hint)
}

/// The fault of the cell `cell`, the JSON of a `cell` op without its `op`,
/// `sheet`, `at` and `replaceFormat`, that `reason` says. The place is a key
/// of the op.
pub(super) fn of_cell(reason: &RowsJsonReason, cell: &Value) -> OpFault {
    let (reason_of, hint) = describe(reason, form_of(Some(cell), None));
    let pointer = match reason {
        RowsJsonReason::UnknownKey(key) => format!("/{}", token(key)),
        RowsJsonReason::StyleName(_) => String::from("/style"),
        _ => String::new(),
    };
    OpFault::at(reason_of, &pointer, &hint)
}

/// The reason and the hint of `reason`. `form` is how the cell's type writes a
/// value, for a text that is not one. The keys the JSON of rows takes are
/// all in lower case, so a key written in snake_case has no spelling to be
/// taken for and the hint of an unknown key is empty.
fn describe(reason: &RowsJsonReason, form: &str) -> (OpReason, String) {
    let hint = |text: &str| text.to_owned();
    match reason {
        RowsJsonReason::NotObject => (OpReason::NotObject, hint("")),
        RowsJsonReason::MissingKey(key) => (OpReason::Required, hint(key)),
        RowsJsonReason::UnknownKey(_) => (OpReason::UnknownKey, hint("")),
        RowsJsonReason::NotArray => (OpReason::WrongType, hint("an array")),
        RowsJsonReason::RowNumber => (OpReason::OutOfRange, hint("1 to 1048576")),
        RowsJsonReason::RowHeight => (OpReason::OutOfRange, hint("0 to 409")),
        RowsJsonReason::ColumnType(_) => (OpReason::UnknownValue, hint("")),
        RowsJsonReason::StyleName(_) => (OpReason::StyleUndeclared, hint("")),
        RowsJsonReason::TagCount => (OpReason::TagsTooMany, hint("")),
        RowsJsonReason::Mismatch { expected, .. } => (OpReason::WrongType, hint(expected.name())),
        RowsJsonReason::Value(_) => (OpReason::ValueTextInvalid, hint(form)),
        RowsJsonReason::InexactInteger => (OpReason::InexactInteger, hint("")),
        RowsJsonReason::TooManyCells => (OpReason::OutOfRange, hint("16384")),
    }
}

/// The place of the fault in the `rows` op, as a JSON Pointer.
fn pointer(error: &RowsJsonError, batch: &Value) -> String {
    let key = |key: &str| format!("/{}", token(key));
    match (error.at, &error.reason) {
        (JsonAt::Root, RowsJsonReason::UnknownKey(name)) => key(name),
        (JsonAt::Root, RowsJsonReason::NotArray) => {
            let columns = batch.get("columns").is_some_and(|value| !value.is_array());
            String::from(if columns { "/columns" } else { "/rows" })
        }
        (JsonAt::Root, _) => String::new(),
        (JsonAt::Column { .. }, RowsJsonReason::TooManyCells) => String::from("/columns"),
        (JsonAt::Column { index }, reason) => {
            let at = format!("/columns/{index}");
            match reason {
                RowsJsonReason::UnknownKey(name) => format!("{at}{}", key(name)),
                RowsJsonReason::ColumnType(_) => format!("{at}/type"),
                RowsJsonReason::StyleName(_) => format!("{at}/style"),
                _ => at,
            }
        }
        (JsonAt::Row { index }, reason) => {
            let at = format!("/rows/{index}");
            match reason {
                RowsJsonReason::UnknownKey(name) => format!("{at}{}", key(name)),
                RowsJsonReason::RowNumber => row_pointer(batch, index),
                RowsJsonReason::RowHeight => format!("{at}/height"),
                RowsJsonReason::NotArray | RowsJsonReason::TooManyCells => format!("{at}/cells"),
                _ => at,
            }
        }
        (
            JsonAt::Cell {
                row_index,
                cell_index,
                ..
            },
            _,
        ) => format!("/rows/{row_index}/cells/{cell_index}"),
    }
}

/// The place of a row of `rows` whose `row` was written when the row is
/// given by the key (`/rows/3/row`), and the row itself when it was left out
/// (`/rows/3`).
pub(super) fn row_pointer(batch: &Value, index: usize) -> String {
    let at = format!("/rows/{index}");
    match row(batch, index) {
        Some(value) if has_row(value) => format!("{at}/row"),
        _ => at,
    }
}

/// The element `index` of the `rows` of `batch`.
fn row(batch: &Value, index: usize) -> Option<&Value> {
    batch.get("rows")?.get(index)
}

/// Whether the row `value` gives its `row`.
fn has_row(value: &Value) -> bool {
    value.get("row").is_some()
}

/// The cell `cell_index` of the row `row_index` of `batch`.
fn cell(batch: &Value, row_index: usize, cell_index: usize) -> Option<&Value> {
    row(batch, row_index)?.get("cells")?.get(cell_index)
}

/// The declaration of the column `cell_index` of `batch`.
fn column(batch: &Value, cell_index: usize) -> Option<&Value> {
    batch.get("columns")?.get(cell_index)
}

/// How a value of the cell `cell` is written, by its tag, or by the type of
/// its `column` when it is a plain value or a `value` tag.
fn form_of(cell: Option<&Value>, column: Option<&Value>) -> &'static str {
    let tagged = cell.and_then(Value::as_object);
    let tag = tagged.and_then(|map| {
        map.keys()
            .find(|key| !["style", "value"].contains(&key.as_str()))
    });
    let declared = column.and_then(|column| column.get("type")?.as_str());
    match tag.map(String::as_str).or(declared) {
        Some("date") => "YYYY-MM-DD",
        Some("time") => "hh:mm:ss",
        Some("datetime") => "YYYY-MM-DDThh:mm:ss",
        Some("duration") => "h:mm:ss",
        Some("error") => "#N/A",
        _ => "",
    }
}

#[cfg(test)]
mod tests;
