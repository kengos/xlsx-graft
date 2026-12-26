//! [`StatedFormula`]: a formula as a view returns it, whole and as the
//! workbook holds it, or the reason it is left out.
//!
//! A view returns a formula only when it is at most [`MAX_FORMULA_UNITS`]
//! UTF-16 code units and holds no character that may not appear in text
//! ([`is_unsafe_in_text`]). A formula is never cut and no character is
//! removed from it: a changed formula can still be a valid one with another
//! result.

use crate::value::{Escape, write_escaped};
use serde::{Serialize, Serializer};
use std::fmt;
use xlsx_graft_diagnostics::{CellEcho, is_unsafe_in_text};
use xlsx_graft_read::FormulaText;
use xlsx_graft_write::formula::MAX_FORMULA_UNITS;

/// A formula as a view returns it: in JSON, the one key `formula` or
/// `formulaOmitted`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum StatedFormula {
    /// The whole formula, in the form the file holds it: no `=`, and the
    /// prefixes of newer functions kept.
    #[serde(rename = "formula")]
    Stated(String),
    /// The formula is not returned.
    #[serde(rename = "formulaOmitted")]
    Omitted(FormulaOmitted),
}

/// Why a view does not return a formula. More reasons may be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaOmitted {
    /// The formula is longer than [`MAX_FORMULA_UNITS`] UTF-16 code units,
    /// or than the formula text the reading keeps: `maxFormulaBytes` for one
    /// formula, `maxRowBytes` for the formulas of one row together.
    TooLong,
    /// The formula holds a control character other than the tab, the line
    /// feed and the carriage return, a bidirectional formatting character,
    /// a line or paragraph separator, or a tag character.
    UnsafeCharacters,
    /// The cell takes its formula from a shared formula, and that formula
    /// cannot be written for the cell.
    Shared,
    /// The formula is that of a data table.
    DataTable,
    /// The cell has a formula, and what the file holds cannot be taken as the
    /// whole formula of the cell: an unknown `t`, an element inside the `f`
    /// that may not be passed over, or an array formula whose `ref` is not a
    /// range starting at the cell.
    Unreadable,
    /// The formulas returned, or the text written for the cells of shared
    /// formulas, reached a limit of the view.
    Limit,
}

impl FormulaOmitted {
    /// The value JSON and text write: `tooLong`, `unsafeCharacters`,
    /// `shared`, `dataTable`, `unreadable` or `limit`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooLong => "tooLong",
            Self::UnsafeCharacters => "unsafeCharacters",
            Self::Shared => "shared",
            Self::DataTable => "dataTable",
            Self::Unreadable => "unreadable",
            Self::Limit => "limit",
        }
    }
}

impl Serialize for FormulaOmitted {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl StatedFormula {
    /// What a view returns of `text`. A formula that is too long and holds
    /// an unsafe character is left out as too long.
    pub(crate) fn of(text: FormulaText) -> Self {
        match text {
            FormulaText::TooLong => Self::Omitted(FormulaOmitted::TooLong),
            FormulaText::Whole(text) if is_too_long(&text) => {
                Self::Omitted(FormulaOmitted::TooLong)
            }
            FormulaText::Whole(text) if text.chars().any(is_unsafe_in_text) => {
                Self::Omitted(FormulaOmitted::UnsafeCharacters)
            }
            FormulaText::Whole(text) => Self::Stated(text),
        }
    }

    /// The characters of the formula returned; 0 for one left out.
    pub(crate) fn chars(&self) -> usize {
        match self {
            Self::Stated(text) => text.chars().count(),
            Self::Omitted(_) => 0,
        }
    }

    /// Writes the formula to `out` for a person, not a contract: `=` and the
    /// formula, cut to 1,000 characters with `…` as the text of a cell is,
    /// and escaped as `escape` says; or the reason in parentheses, as
    /// `(tooLong)`.
    ///
    /// # Errors
    ///
    /// An error of `out`.
    pub fn write_text(&self, out: &mut dyn fmt::Write, escape: Escape) -> fmt::Result {
        match self {
            Self::Stated(text) => {
                let text = CellEcho::new(text);
                out.write_char('=')?;
                write_escaped(out, text.as_str(), escape)?;
                if text.truncated() {
                    out.write_char('…')?;
                }
                Ok(())
            }
            Self::Omitted(reason) => write!(out, "({})", reason.as_str()),
        }
    }
}

/// Whether `text` is longer than [`MAX_FORMULA_UNITS`] UTF-16 code units.
pub(crate) fn is_too_long(text: &str) -> bool {
    text.encode_utf16().count() > MAX_FORMULA_UNITS
}

#[cfg(test)]
mod tests;
