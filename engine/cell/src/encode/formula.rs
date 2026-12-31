//! The `<f>` and the `<v>` of a formula cell (ECMA-376-1:2016 §18.3.1.40,
//! §18.3.1.96): what [`EncodedCell`](super::EncodedCell) makes of
//! [`CellValue::Formula`](crate::CellValue::Formula).
//!
//! The formula and a string result are escaped as ST_Xstring
//! ([`escape`]) and then as XML ([`xml_text`]), in that order, as the text
//! of a string cell is. A formula's length is not checked here: the
//! caller's `prepare` of xlsx-graft-write checks it against
//! `MAX_FORMULA_UNITS`. An empty formula is not refused here (`prepare`
//! refuses it) and is written as `<f></f>`.

use super::Written;
use super::encoded::Body;
use super::number::number;
use super::text::truncate;
use crate::{CellError, CellRef, ErrorValue, FormulaKind, FormulaResult, escape, xml_text};
use std::convert::Infallible;
use std::num::NonZeroU32;

/// The `t` and the body of the `<c>` of the formula `text` of `kind` in the
/// cell `at`, with `result`, and whether the string result was whole.
///
/// # Errors
///
/// [`CellError::ArrayRange`] when `kind` has a last cell above or to the left
/// of `at`, and [`CellError::NotFinite`] for a number result that is not
/// finite.
pub(super) fn body(
    text: &str,
    kind: FormulaKind,
    result: Option<FormulaResult<'_>>,
    at: CellRef,
) -> Result<(Option<&'static str>, Body, Written), CellError> {
    let array = last(kind).map(|last| range(at, last)).transpose()?;
    let (t, value, written) = match result {
        None => (None, None, Written::Whole),
        Some(FormulaResult::Number(x)) => (None, Some(number(x)?), Written::Whole),
        Some(FormulaResult::String(text)) => {
            let (text, written) = truncate(text);
            (Some("str"), Some(escaped(text)), written)
        }
        Some(FormulaResult::Bool(b)) => (Some("b"), Some(bool_text(b)), Written::Whole),
        Some(FormulaResult::Error(e)) => (Some("e"), Some(error_text(e)), Written::Whole),
    };
    let text = escaped(text);
    Ok((t, Body::Formula { array, text, value }, written))
}

/// The `cm` of a cell holding a formula of `kind`: only a dynamic array
/// formula has one.
pub(super) fn metadata(kind: FormulaKind) -> Option<NonZeroU32> {
    match kind {
        FormulaKind::DynamicArray { metadata, .. } => Some(metadata),
        _ => None,
    }
}

/// The last cell of the range an array formula of `kind` covers.
fn last(kind: FormulaKind) -> Option<CellRef> {
    match kind {
        FormulaKind::Array { last } | FormulaKind::DynamicArray { last, .. } => Some(last),
        _ => None,
    }
}

/// The `ref` of an array formula in `at` that ends at `last`: the cell
/// when they are the same, the range otherwise.
fn range(at: CellRef, last: CellRef) -> Result<String, CellError> {
    if last.row() < at.row() || last.column() < at.column() {
        return Err(CellError::ArrayRange);
    }
    if last == at {
        Ok(at.to_string())
    } else {
        Ok(format!("{at}:{last}"))
    }
}

/// `text` as ST_Xstring ([`escape`]) and then as the text of an XML
/// element ([`xml_text`]).
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let done = escape::<Infallible>(text, |piece| {
        xml_text(piece, |xml| {
            out.push_str(xml);
            Ok(())
        })
    });
    // `Infallible` has no value, so `done` is always `Ok`.
    done.unwrap_or_default();
    out
}

/// The `<v>` of a boolean.
fn bool_text(b: bool) -> String {
    String::from(if b { "1" } else { "0" })
}

/// The `<v>` of an error value.
fn error_text(e: ErrorValue) -> String {
    e.text().to_owned()
}

#[cfg(test)]
mod tests;
