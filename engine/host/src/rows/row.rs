//! What a row's object and the other objects of a batch share: the check of
//! their keys and the reading of a row's number and height.

use super::MAX_CELLS;
use super::error::{JsonAt, RowsJsonError, RowsJsonReason, echo};
use serde_json::{Map, Value};
use xlsx_graft_cell::CellRef;

/// The greatest height a row has, in points: the greatest row height Excel
/// accepts. `RowsWriter::push` refuses a height past it as well.
const MAX_HEIGHT: f64 = 409.0;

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

/// What a row object says besides its cells' values: the row's number and
/// height, and the elements of its `cells`.
pub(super) struct Head<'a> {
    pub(super) number: u32,
    pub(super) height: Option<f64>,
    pub(super) cells: &'a [Value],
}

/// Reads the element `index` of `rows`, `row`, which follows the row
/// `previous`, up to its cells: its keys, then its `row`, then its `height`,
/// then `cells` (an array of at most 16,384 elements).
pub(super) fn read_head(
    row: &Value,
    index: usize,
    previous: u32,
) -> Result<Head<'_>, RowsJsonError> {
    let here = JsonAt::Row { index };
    let fault = |reason| RowsJsonError { at: here, reason };
    let object = row
        .as_object()
        .ok_or_else(|| fault(RowsJsonReason::NotObject))?;
    check_keys(object, &["row", "height", "cells"]).map_err(fault)?;
    let number = read_number(object, here, previous)?;
    let height = read_height(object, here)?;
    let cells = match object.get("cells") {
        None => return Err(fault(RowsJsonReason::MissingKey("cells"))),
        Some(Value::Array(array)) => array,
        Some(_) => return Err(fault(RowsJsonReason::NotArray)),
    };
    if cells.len() > MAX_CELLS {
        return Err(fault(RowsJsonReason::TooManyCells));
    }
    Ok(Head {
        number,
        height,
        cells,
    })
}

/// The `row` of the row object `object`, which is at `here`: a row number
/// (see `row_number`), or, when the key is left out, the row after
/// `previous` (the number of the row before it, or the last row of an earlier
/// batch for the first). An error when the number is not one, or when the row
/// after `previous` is past row 1,048,576.
fn read_number(
    object: &Map<String, Value>,
    here: JsonAt,
    previous: u32,
) -> Result<u32, RowsJsonError> {
    let fault = || RowsJsonError {
        at: here,
        reason: RowsJsonReason::RowNumber,
    };
    match object.get("row") {
        Some(value) => row_number(value).ok_or_else(fault),
        None => previous
            .checked_add(1)
            .filter(|number| *number <= CellRef::MAX_ROW)
            .ok_or_else(fault),
    }
}

/// The height of the row object `object`, which is at `here`: `None` when
/// the key `height` is left out, else a number from 0 to 409 (the greatest
/// row height Excel accepts) or an error.
fn read_height(object: &Map<String, Value>, here: JsonAt) -> Result<Option<f64>, RowsJsonError> {
    let Some(value) = object.get("height") else {
        return Ok(None);
    };
    let height = value
        .as_f64()
        .filter(|height| (0.0..=MAX_HEIGHT).contains(height));
    match height {
        Some(height) => Ok(Some(height)),
        None => Err(RowsJsonError {
            at: here,
            reason: RowsJsonReason::RowHeight,
        }),
    }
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
