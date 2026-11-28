//! The decoding of one cell of a row: `null`, a plain value read by the
//! column's type, or a tagged object.

use super::Styles;
use super::column::{Column, ColumnType};
use super::error::{JsonKind, RowsJsonReason, echo};
use serde_json::{Map, Number, Value};
use xlsx_graft_cell::{CellValue, Date, DateTime, Elapsed, ErrorValue, Time, ValueError};

/// A cell to write: its cell format and its value; `None` for a cell that is
/// not written (`null`).
pub(super) type Decoded<'a> = Option<(Option<u32>, CellValue<'a>)>;

/// The number `styles` gives to the cell format named by the string `value`:
/// [`RowsJsonReason::Mismatch`] when `value` is not a string,
/// [`RowsJsonReason::StyleName`] when `styles` returns `None` for it.
pub(super) fn style_name(value: &Value, styles: Styles<'_>) -> Result<u32, RowsJsonReason> {
    let name = value.as_str().ok_or(RowsJsonReason::Mismatch {
        expected: ColumnType::String,
        found: JsonKind::of(value),
    })?;
    styles(name).ok_or_else(|| RowsJsonReason::StyleName(echo(name)))
}

/// Decodes the cell `value` with the type and the cell format of the declared
/// column `column`; `column` is `None` for a column that is not declared,
/// which is read as `auto` with no cell format.
pub(super) fn decode<'a>(
    value: &'a Value,
    column: Option<&Column>,
    styles: Styles<'_>,
) -> Result<Decoded<'a>, RowsJsonReason> {
    let kind = column.map_or(ColumnType::Auto, |column| column.kind);
    let column_style = column.and_then(|column| column.style);
    match value {
        Value::Null => Ok(None),
        Value::Object(object) => {
            let (style, value) = tagged(object, kind, styles)?;
            Ok(Some((style.or(column_style), value)))
        }
        plain => Ok(Some((column_style, typed(plain, kind)?))),
    }
}

/// The cell format and the value of a tagged object.
fn tagged<'a>(
    object: &'a Map<String, Value>,
    kind: ColumnType,
    styles: Styles<'_>,
) -> Result<(Option<u32>, CellValue<'a>), RowsJsonReason> {
    let style = object
        .get("style")
        .map(|name| style_name(name, styles))
        .transpose()?;
    let mut tags = object.iter().filter(|(key, _)| key.as_str() != "style");
    let first = tags.next();
    if tags.next().is_some() {
        return Err(RowsJsonReason::TagCount);
    }
    let Some((tag, value)) = first else {
        return Ok((style, CellValue::Empty));
    };
    let value = match (tag.as_str(), value) {
        ("value", Value::Null) => CellValue::Empty,
        ("value", value) => typed(value, kind)?,
        ("error", Value::String(text)) => ErrorValue::from_text(text)
            .map(CellValue::Error)
            .ok_or(ValueError::Form)?,
        ("error", other) => return Err(mismatch(ColumnType::String, other)),
        (name, value) => match ColumnType::from_name(name) {
            Some(tag_type) if tag_type != ColumnType::Auto => typed(value, tag_type)?,
            _ => return Err(RowsJsonReason::UnknownKey(echo(name))),
        },
    };
    Ok((style, value))
}

/// `value` read as a `kind`.
fn typed(value: &Value, kind: ColumnType) -> Result<CellValue<'_>, RowsJsonReason> {
    Ok(match (kind, value) {
        (ColumnType::Auto | ColumnType::String, Value::String(text)) => CellValue::String(text),
        (ColumnType::Auto | ColumnType::Number, Value::Number(number)) => number_value(number)?,
        (ColumnType::Auto | ColumnType::Bool, Value::Bool(flag)) => CellValue::Bool(*flag),
        (ColumnType::Date, Value::String(text)) => CellValue::Date(Date::from_iso(text)?),
        (ColumnType::Time, Value::String(text)) => CellValue::Time(Time::from_iso(text)?),
        (ColumnType::DateTime, Value::String(text)) => {
            CellValue::DateTime(DateTime::from_iso(text)?)
        }
        (ColumnType::Duration, Value::String(text)) => {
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
fn number_value(number: &Number) -> Result<CellValue<'static>, RowsJsonReason> {
    if let Some(integer) = number.as_i64() {
        return match integer.unsigned_abs() > MAX_EXACT {
            true => Err(RowsJsonReason::InexactInteger),
            false => Ok(CellValue::Integer(integer)),
        };
    }
    if number.as_u64().is_some() {
        return Err(RowsJsonReason::InexactInteger);
    }
    // `as_f64` is `None` only for a number `serde_json`'s `arbitrary_precision`
    // holds that no `f64` holds, and this crate does not enable it. NaN is
    // what `RowsWriter::push` refuses with `CellRefused` (`NotFinite`), so such
    // a number never reaches a cell.
    Ok(CellValue::Number(number.as_f64().unwrap_or(f64::NAN)))
}

fn mismatch(expected: ColumnType, found: &Value) -> RowsJsonReason {
    RowsJsonReason::Mismatch {
        expected,
        found: JsonKind::of(found),
    }
}
