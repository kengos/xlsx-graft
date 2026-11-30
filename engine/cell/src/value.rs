//! [`CellValue`] and [`ErrorValue`]: what a cell is written as, and (in
//! `value/formula.rs`) [`FormulaKind`] and [`FormulaResult`] for a formula.

use crate::{Date, DateTime, Elapsed, Time};

mod formula;

pub use formula::{FormulaKind, FormulaResult};

/// What a cell holds, as [`write_cell`](crate::write_cell) writes it.
///
/// A [`CellValue::String`] that could be read as a formula, a number or a
/// date (`=A1`, `00123`, `2024-01-01`) is also written as an inline string.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum CellValue<'a> {
    /// A cell without a value, which may carry only a cell format (`s`).
    Empty,
    /// Text, written as an inline string (`t="inlineStr"`).
    String(&'a str),
    /// A number; NaN and the infinities are refused with
    /// [`CellError::NotFinite`](crate::CellError::NotFinite).
    Number(f64),
    /// An integer; one whose absolute value is past 2^53 is refused with
    /// [`CellError::InexactInteger`](crate::CellError::InexactInteger).
    Integer(i64),
    /// A boolean (`t="b"`).
    Bool(bool),
    /// An error value (`t="e"`).
    Error(ErrorValue),
    /// A date, written as a serial date-time in the date system given to
    /// [`write_cell`](crate::write_cell).
    Date(Date),
    /// A time of day, written as the fraction of a day it is.
    Time(Time),
    /// A date and a time of day, written as a serial date-time.
    DateTime(DateTime),
    /// An elapsed time, written as the days it is.
    Elapsed(Elapsed),
    /// A string held by number in the shared strings table (`t="s"`), as
    /// [`SharedStringsWriter::push`](crate::SharedStringsWriter::push)
    /// numbers it.
    SharedString(u64),
    /// A formula, with the value it was last calculated to if the caller
    /// has one (`<f>` and `<v>`).
    ///
    /// `text` is the formula as it is written in the file: without the
    /// leading `=`, with the prefixes of the functions Excel for Mac saves
    /// (`_xlfn.`). The caller passes the `text` that `prepare` of
    /// xlsx-graft-write returns; a formula that did not go through it is
    /// written with no prefix. An empty `text` is written as it is, not
    /// refused. The `text` is escaped as a string is (`_xHHHH_`, then XML),
    /// and a formula's length is not checked.
    ///
    /// `result` is `None` for a formula with no value: no `<v>` and no `t`
    /// are written, and the application calculates it when it opens the
    /// workbook. A shared formula is never written.
    Formula {
        /// The formula's text.
        text: &'a str,
        /// How the formula is written.
        kind: FormulaKind,
        /// The value it was last calculated to.
        result: Option<FormulaResult<'a>>,
    },
}

/// An error value of a cell (ST_CellType `e`; the seven of ECMA-376-1:2016
/// §18.17.3 and `#GETTING_DATA`, which MS-OI29500 adds on §18.17.3,
/// note a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorValue {
    /// `#NULL!`: an intersection of two ranges that do not intersect.
    Null,
    /// `#DIV/0!`: a division by zero.
    DivZero,
    /// `#VALUE!`: an operand of the wrong type.
    Value,
    /// `#REF!`: a reference to a cell that is not there.
    Ref,
    /// `#NAME?`: a name that is not defined.
    Name,
    /// `#NUM!`: a number that is out of range.
    Num,
    /// `#N/A`: a value that is not available.
    NotAvailable,
    /// `#GETTING_DATA`: a value that is still being fetched (MS-OI29500 on
    /// §18.17.3, note a).
    GettingData,
}

impl ErrorValue {
    /// Every error value, in the order of the enum.
    const ALL: [Self; 8] = [
        Self::Null,
        Self::DivZero,
        Self::Value,
        Self::Ref,
        Self::Name,
        Self::Num,
        Self::NotAvailable,
        Self::GettingData,
    ];

    /// The error value whose text is exactly `text` (`#N/A`, `#DIV/0!`, …,
    /// as a cell's `<v>` holds it, in upper case); `None` for any other
    /// text.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|error| error.text() == text)
    }

    /// The text of the error value, as a cell's `<v>` holds it.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Null => "#NULL!",
            Self::DivZero => "#DIV/0!",
            Self::Value => "#VALUE!",
            Self::Ref => "#REF!",
            Self::Name => "#NAME?",
            Self::Num => "#NUM!",
            Self::NotAvailable => "#N/A",
            Self::GettingData => "#GETTING_DATA",
        }
    }
}

#[cfg(test)]
mod tests;
