//! What a row's object and the other objects of a batch share: the check of
//! their keys and the reading of a row's number.

use super::error::{JsonAt, RowsJsonError, RowsJsonReason, echo};
use serde_json::{Map, Value};
use xlsx_graft_cell::CellRef;

/// A key of `object` that is not in `allowed` is an error naming it.
pub(super) fn check_keys(
    object: &Map<String, Value>,
    allowed: &[&str],
) -> Result<(), RowsJsonReason> {
    match object.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(RowsJsonReason::UnknownKey(echo(key))),
        None => Ok(()),
    }
}

/// The `row` of the row object `object`, which is at `here`: a row number
/// (see `row_number`), or an error when the key is missing or its value is not
/// one.
pub(super) fn read_number(object: &Map<String, Value>, here: JsonAt) -> Result<u32, RowsJsonError> {
    let fault = |reason| RowsJsonError { at: here, reason };
    let value = object
        .get("row")
        .ok_or_else(|| fault(RowsJsonReason::MissingKey("row")))?;
    row_number(value).ok_or_else(|| fault(RowsJsonReason::RowNumber))
}

/// The row number `value` is: an integer from 1 to 1,048,576, which a
/// number with a zero fraction (`2.0`, `1e1`) is too, as JSON Schema's
/// `integer` has it.
pub(super) fn row_number(value: &Value) -> Option<u32> {
    let in_range = |number: &u32| (1..=CellRef::MAX_ROW).contains(number);
    if let Some(number) = value.as_u64().and_then(|number| u32::try_from(number).ok()) {
        return Some(number).filter(in_range);
    }
    let float = value.as_f64()?;
    let whole = float.fract() == 0.0 && (1.0..=f64::from(CellRef::MAX_ROW)).contains(&float);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "`whole` says `float` is an integer from 1 to 1,048,576, which a u32 holds"
    )]
    whole.then_some(float as u32)
}
