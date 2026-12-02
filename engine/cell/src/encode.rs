//! [`write_cell`]: a cell's value written as its `<c>` element, by
//! [`EncodedCell`] (`encode/encoded.rs`), which checks the value and writes
//! it; the `<t>` text, the `<v>` number and the `<f>` formula it holds are
//! made by the other modules of `encode/`.
//!
//! The `<c>` element is ECMA-376-1:2016 §18.3.1.4. A value that is refused
//! is refused before anything is written, so `out` gets no byte of it.

mod encoded;
mod formula;
mod number;
mod shared;
mod text;

pub use encoded::EncodedCell;
pub use number::number as number_text;
pub use shared::SharedStringsWriter;
pub use text::truncate as truncate_text;

use crate::{CellError, CellRef, CellValue, DateSystem};
use std::io::Write;

/// Whether the `<t>` written holds the whole of the string given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a cut text is written, but not all of it"]
pub enum Written {
    /// The string was written whole.
    Whole,
    /// The string was longer than 32,767 UTF-16 code units, the most Excel
    /// for Mac keeps in a string, and was cut at a character boundary.
    Truncated,
}

/// Writes `value` as the cell `at`, with the cell format `style` (the
/// index into `cellXfs`; none and 0, the default, write no `s`).
///
/// The `t` attribute is written for text (`inlineStr`), a boolean (`b`), an
/// error value (`e`), a shared string (`s`) and the result of a formula
/// (`str`, `b` or `e`; a number result and a formula with no result have
/// none): a number and a date or time have none, and `t="d"` is never
/// written. A string that could be read as a formula, a number or a date
/// (`=A1`, `00123`, `2024-01-01`) is also written as an inline string. A
/// [`CellValue::Formula`] is `<f>` and, with a result, `<v>`, and a
/// dynamic array formula's cell has `cm`; the formula text is written as
/// given, without a check of its length, and an empty one is not refused.
/// `system` is the date system the workbook counts a date, time or elapsed
/// time in.
///
/// A string, or a formula's string result, longer than 32,767 UTF-16 code
/// units is cut, which the returned [`Written::Truncated`] says (the
/// formula's text is not cut).
///
/// # Errors
///
/// [`CellError::NotFinite`] and [`CellError::InexactInteger`] for a number
/// or an integer a cell cannot hold, [`CellError::DateOutOfRange`] for a
/// date, date-time or elapsed time `system` has no serial date-time for, and
/// [`CellError::ArrayRange`] for an array formula whose last cell is above
/// or to the left of `at`; each is returned before anything is written to
/// `out`. [`CellError::Io`] when writing to `out` fails.
pub fn write_cell(
    out: &mut impl Write,
    at: CellRef,
    style: Option<u32>,
    value: &CellValue<'_>,
    system: DateSystem,
) -> Result<Written, CellError> {
    let (cell, written) = EncodedCell::new(value, at, system)?;
    cell.write(out, at, style, "")?;
    Ok(written)
}

#[cfg(test)]
mod tests;
