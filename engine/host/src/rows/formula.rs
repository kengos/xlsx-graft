//! The `formula` tag of a cell with its `result` and `array`: what a formula
//! cell is written as ([`formula`]), and the keys `result` and `array` of a
//! cell that has no `formula` ([`stray`]). The formula itself is checked
//! when its key is read (`raw.rs`), because its text is made there.

use super::Lookups;
use super::cell::{CellFault, mismatch, number_value};
use super::column::ColumnType;
use super::error::RowsJsonReason;
use super::raw::{RawScalar, RawTagged};
use xlsx_graft_cell::{CellRef, CellValue, FormulaKind, FormulaResult};
use xlsx_graft_write::sheet::CellRange;

/// [`RowsJsonReason::UnknownKey`] for the first, in dictionary order, of the
/// keys `array` and `result` that `object` has, when its tag is not
/// `formula`: they are keys of a formula cell only.
pub(super) fn stray(object: &RawTagged<'_>) -> Result<(), RowsJsonReason> {
    let formula = (object.tag.as_ref()).is_some_and(|(tag, _)| &**tag == "formula");
    let keys = [("array", &object.array), ("result", &object.result)];
    match keys.iter().find(|(_, value)| value.is_some()) {
        Some((key, _)) if !formula => Err(RowsJsonReason::UnknownKey((*key).to_owned())),
        _ => Ok(()),
    }
}

/// The formula cell the tag `formula` with the value `value` makes, written
/// at `at`. The faults come in this order: the value is not a string, the
/// formula is refused, the `array`, then the `result`.
pub(super) fn formula<'a>(
    object: &'a RawTagged<'_>,
    value: &RawScalar<'_>,
    at: CellRef,
    lookups: &Lookups<'_>,
) -> Result<CellValue<'a>, CellFault> {
    let key = CellFault::at_key("formula");
    let prepared = (object.prepared.as_ref()).ok_or_else(|| mismatch(ColumnType::String, value));
    let prepared = prepared.map_err(&key)?;
    let prepared = (prepared.as_ref()).map_err(|error| RowsJsonReason::Formula(error.clone()));
    let prepared = prepared.map_err(&key)?;
    let kind = kind(prepared.spills, object.array.as_ref(), at, lookups);
    let kind = kind.map_err(CellFault::at_key("array"))?;
    let result = result(object.result.as_ref(), lookups.formula_results);
    let result = result.map_err(CellFault::at_key("result"))?;
    Ok(CellValue::Formula {
        text: &prepared.text,
        kind,
        result,
    })
}

/// How the formula is written: a dynamic array when it `spills` (the range
/// ends at the `array`'s bottom-right cell, or at `at` when there is none),
/// else an array formula when there is an `array`, else an ordinary formula.
fn kind(
    spills: bool,
    array: Option<&RawScalar<'_>>,
    at: CellRef,
    lookups: &Lookups<'_>,
) -> Result<FormulaKind, RowsJsonReason> {
    let last = array.map(|array| array_end(array, at)).transpose()?;
    Ok(if spills {
        FormulaKind::DynamicArray {
            last: last.unwrap_or(at),
            metadata: (lookups.dynamic_array)(),
        }
    } else {
        last.map_or(FormulaKind::Normal, |last| FormulaKind::Array { last })
    })
}

/// The bottom-right cell of the `array`, a range (`E3:E5`, its corners in
/// either order) or a cell, whose top-left cell must be `at`.
fn array_end(array: &RawScalar<'_>, at: CellRef) -> Result<CellRef, RowsJsonReason> {
    let text = array
        .as_str()
        .ok_or_else(|| mismatch(ColumnType::String, array))?;
    let range = CellRange::parse(text).map_err(|_| RowsJsonReason::ArrayRange)?;
    if range.first() != at {
        return Err(RowsJsonReason::ArrayNotAtCell(at));
    }
    Ok(range.last())
}

/// The value the formula was last calculated to: the `result` when there is
/// one and `write` says it is written (it is checked either way).
fn result<'a>(
    raw: Option<&'a RawScalar<'_>>,
    write: bool,
) -> Result<Option<FormulaResult<'a>>, RowsJsonReason> {
    let checked = raw.map(checked).transpose()?;
    Ok(checked.filter(|_| write))
}

/// The `result` `raw` is: a number (by the rule of a cell's number), a
/// string or a boolean.
fn checked<'a>(raw: &'a RawScalar<'_>) -> Result<FormulaResult<'a>, RowsJsonReason> {
    match raw {
        RawScalar::Str(text) => Ok(FormulaResult::String(text)),
        RawScalar::Bool(flag) => Ok(FormulaResult::Bool(*flag)),
        RawScalar::Number(number) => {
            number_value(*number).map(|_| FormulaResult::Number(number.as_f64()))
        }
        other => Err(RowsJsonReason::ResultType {
            found: other.kind(),
        }),
    }
}
