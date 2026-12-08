//! The decoding of one cell of a row: `null`, a plain value read by the
//! column's type, or a tagged object.

use super::Lookups;
use super::column::{Column, ColumnType};
use super::error::{RowsJsonReason, ValueForm, echo};
use super::raw::{RawCell, RawNumber, RawScalar, RawTagged};
use xlsx_graft_cell::{CellValue, Date, DateTime, Elapsed, ErrorValue, Time, ValueError};

/// What is wrong with a cell: the reason, and how the text of the cell is
/// meant to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellFault {
    pub(crate) reason: RowsJsonReason,
    pub(crate) form: ValueForm,
}

impl From<RowsJsonReason> for CellFault {
    fn from(reason: RowsJsonReason) -> Self {
        Self {
            reason,
            form: ValueForm::Other,
        }
    }
}

/// The fault `reason` of the text of a value read as a `kind`.
fn typed_fault(kind: ColumnType) -> impl Fn(RowsJsonReason) -> CellFault {
    move |reason| CellFault {
        reason,
        form: match kind {
            ColumnType::Date => ValueForm::Date,
            ColumnType::Time => ValueForm::Time,
            ColumnType::DateTime => ValueForm::DateTime,
            ColumnType::Duration => ValueForm::Duration,
            _ => ValueForm::Other,
        },
    }
}

/// A cell to write: its cell format and its value; `None` for a cell that is
/// not written (`null`).
pub(crate) type Decoded<'a> = Option<(Option<u32>, CellValue<'a>)>;

/// The number `lookups.style` gives to the cell format named by the string
/// `value`: [`RowsJsonReason::Mismatch`] when `value` is not a string,
/// [`RowsJsonReason::StyleName`] when `lookups.style` returns `None` for it.
pub(super) fn style_name(
    value: &RawScalar<'_>,
    lookups: &Lookups<'_>,
) -> Result<u32, RowsJsonReason> {
    let name = value.as_str().ok_or(RowsJsonReason::Mismatch {
        expected: ColumnType::String,
        found: value.kind(),
    })?;
    (lookups.style)(name).ok_or_else(|| RowsJsonReason::StyleName(echo(name)))
}

/// Decodes the cell `cell` with the type and the cell format of the declared
/// column `column`; `column` is `None` for a column that is not declared,
/// which is read as `auto` with no cell format.
pub(crate) fn decode<'a>(
    cell: &'a RawCell<'_>,
    column: Option<&Column>,
    lookups: &Lookups<'_>,
) -> Result<Decoded<'a>, CellFault> {
    let kind = column.map_or(ColumnType::Auto, |column| column.kind);
    let column_style = column.and_then(|column| column.style);
    match cell {
        RawCell::Plain(RawScalar::Null) => Ok(None),
        RawCell::Tagged(object) => {
            let (style, value) = tagged(object, kind, lookups)?;
            Ok(Some((style.or(column_style), value)))
        }
        RawCell::Plain(plain) => {
            let value = typed(plain, kind).map_err(typed_fault(kind))?;
            Ok(Some((column_style, value)))
        }
    }
}

/// The cell format and the value of a tagged object.
fn tagged<'a>(
    object: &'a RawTagged<'_>,
    kind: ColumnType,
    lookups: &Lookups<'_>,
) -> Result<(Option<u32>, CellValue<'a>), CellFault> {
    let style = object
        .style
        .as_ref()
        .map(|name| style_name(name, lookups))
        .transpose()?;
    if object.many_tags {
        return Err(RowsJsonReason::TagCount.into());
    }
    let Some((tag, value)) = &object.tag else {
        return Ok((style, CellValue::Empty));
    };
    let value = match (&**tag, value) {
        ("value", RawScalar::Null) => CellValue::Empty,
        ("value", value) => typed(value, kind).map_err(typed_fault(kind))?,
        ("error", RawScalar::Str(text)) => ErrorValue::from_text(text)
            .map(CellValue::Error)
            .ok_or(CellFault {
                reason: ValueError::Form.into(),
                form: ValueForm::Error,
            })?,
        ("error", other) => return Err(mismatch(ColumnType::String, other).into()),
        (name, value) => match ColumnType::from_name(name) {
            Some(tag_type) if tag_type != ColumnType::Auto => {
                typed(value, tag_type).map_err(typed_fault(tag_type))?
            }
            _ => return Err(RowsJsonReason::UnknownKey(echo(name)).into()),
        },
    };
    Ok((style, value))
}

/// `value` read as a `kind`.
fn typed<'a>(value: &'a RawScalar<'_>, kind: ColumnType) -> Result<CellValue<'a>, RowsJsonReason> {
    Ok(match (kind, value) {
        (ColumnType::Auto | ColumnType::String, RawScalar::Str(text)) => CellValue::String(text),
        (ColumnType::Auto | ColumnType::Number, RawScalar::Number(number)) => {
            number_value(*number)?
        }
        (ColumnType::Auto | ColumnType::Bool, RawScalar::Bool(flag)) => CellValue::Bool(*flag),
        (ColumnType::Date, RawScalar::Str(text)) => CellValue::Date(Date::from_iso(text)?),
        (ColumnType::Time, RawScalar::Str(text)) => CellValue::Time(Time::from_iso(text)?),
        (ColumnType::DateTime, RawScalar::Str(text)) => {
            CellValue::DateTime(DateTime::from_iso(text)?)
        }
        (ColumnType::Duration, RawScalar::Str(text)) => {
            CellValue::Elapsed(Elapsed::from_clock_text(text)?)
        }
        _ => return Err(mismatch(kind, value)),
    })
}

/// 2^53: an `f64` holds every integer from -2^53 to 2^53 exactly, and not
/// every integer past it.
const MAX_EXACT: u64 = 1 << 53;

/// An integer of at most 2^53 in absolute value is an integer. An integer
/// from the `i64` or `u64` range past that is refused: it would be rounded
/// as an `f64`. Any other number (a decimal, `1e20`, an integer past the `u64`
/// range, which `serde_json` reads as an `f64`) is a floating point number,
/// and is rounded if it is an integer past 2^53.
fn number_value(number: RawNumber) -> Result<CellValue<'static>, RowsJsonReason> {
    if let Some(integer) = number.as_i64() {
        return match integer.unsigned_abs() > MAX_EXACT {
            true => Err(RowsJsonReason::InexactInteger),
            false => Ok(CellValue::Integer(integer)),
        };
    }
    if number.as_u64().is_some() {
        return Err(RowsJsonReason::InexactInteger);
    }
    Ok(CellValue::Number(number.as_f64()))
}

fn mismatch(expected: ColumnType, found: &RawScalar<'_>) -> RowsJsonReason {
    RowsJsonReason::Mismatch {
        expected,
        found: found.kind(),
    }
}
