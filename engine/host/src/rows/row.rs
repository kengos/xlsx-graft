//! What a row's object and the other objects of a batch share: the check of
//! their keys and the reading of a row's number and height.

use super::error::{JsonAt, RowsJsonError, RowsJsonReason, echo};
use super::raw::{RawCell, RawCells, RawRow, RawScalar};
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
/// height, and its `cells`.
pub(super) struct Head<'a, 'r> {
    pub(super) number: u32,
    pub(super) height: Option<f64>,
    pub(super) cells: &'a [RawCell<'r>],
}

/// Checks the element `index` of `rows`, `row`, which follows the row
/// `previous`, up to its cells: its keys, then its `row`, then its `height`,
/// then `cells` (an array of at most 16,384 elements). `row` is `None` for an
/// element that is not an object.
pub(super) fn read_head<'a, 'r>(
    row: Option<&'a RawRow<'r>>,
    index: usize,
    previous: u32,
) -> Result<Head<'a, 'r>, RowsJsonError> {
    let here = JsonAt::Row { index };
    let fault = |reason| RowsJsonError { at: here, reason };
    let row = row.ok_or_else(|| fault(RowsJsonReason::NotObject))?;
    if let Some(key) = &row.unknown {
        return Err(fault(RowsJsonReason::UnknownKey(echo(key))));
    }
    let number = read_number(row.row.as_ref(), previous).map_err(fault)?;
    let height = read_height(row.height.as_ref()).map_err(fault)?;
    let cells = match &row.cells {
        RawCells::Missing => return Err(fault(RowsJsonReason::MissingKey("cells"))),
        RawCells::NotArray => return Err(fault(RowsJsonReason::NotArray)),
        RawCells::Array { too_many: true, .. } => {
            return Err(fault(RowsJsonReason::TooManyCells));
        }
        RawCells::Array { cells, .. } => cells,
    };
    Ok(Head {
        number,
        height,
        cells,
    })
}

/// The `row` of a row object: a row number (see `row_number`), or, when the
/// key is left out, the row after `previous` (the number of the row before
/// it, or the last row of an earlier batch for the first). An error when the
/// number is not one, or when the row after `previous` is past row 1,048,576.
fn read_number(value: Option<&RawScalar<'_>>, previous: u32) -> Result<u32, RowsJsonReason> {
    match value {
        Some(value) => row_number(value).ok_or(RowsJsonReason::RowNumber),
        None => previous
            .checked_add(1)
            .filter(|number| *number <= CellRef::MAX_ROW)
            .ok_or(RowsJsonReason::RowNumber),
    }
}

/// The height of a row object: `None` when the key `height` is left out,
/// else a number from 0 to 409 (the greatest row height Excel accepts) or an
/// error.
fn read_height(value: Option<&RawScalar<'_>>) -> Result<Option<f64>, RowsJsonReason> {
    let Some(value) = value else {
        return Ok(None);
    };
    let height = match value {
        RawScalar::Number(number) => Some(number.as_f64()),
        _ => None,
    };
    match height.filter(|height| (0.0..=MAX_HEIGHT).contains(height)) {
        Some(height) => Ok(Some(height)),
        None => Err(RowsJsonReason::RowHeight),
    }
}

/// The row number `value` is: an integer from 1 to 1,048,576, which a
/// number with a zero fraction (`2.0`, `1e1`) is too, as JSON Schema's
/// `integer` has it.
fn row_number(value: &RawScalar<'_>) -> Option<u32> {
    let RawScalar::Number(number) = value else {
        return None;
    };
    let in_range = |number: &u32| (1..=CellRef::MAX_ROW).contains(number);
    if let Some(number) = number
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
    {
        return Some(number).filter(in_range);
    }
    let float = number.as_f64();
    let whole = float.fract() == 0.0 && (1.0..=f64::from(CellRef::MAX_ROW)).contains(&float);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "`whole` says `float` is an integer from 1 to 1,048,576, which a u32 holds"
    )]
    whole.then_some(float as u32)
}
