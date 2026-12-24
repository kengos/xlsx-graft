//! [`Bound`] and [`Comparison`]: the values a rule compares a cell with, and
//! how it compares them.

use super::CellValueReason;
use xlsx_graft_cell::{Date, DateSystem, DateTime, Time, number_text};

/// A value a cell is compared with.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Bound {
    /// A whole number, at most 2^53 in absolute value.
    Integer(i64),
    /// A finite number.
    Number(f64),
    /// A date, written as its serial number in the workbook's date system.
    Date(Date),
    /// A time of day, written as the fraction of a day it is.
    Time(Time),
    /// A date and a time of day, written as its serial number in the
    /// workbook's date system.
    DateTime(DateTime),
    /// A formula without `=`, as [`prepare`](crate::formula::prepare) takes
    /// it.
    Formula(String),
}

/// How a cell's value is compared (ST_DataValidationOperator,
/// ECMA-376-1:2016 §18.18.20).
#[derive(Debug, Clone, PartialEq)]
pub enum Comparison {
    /// From `min` to `max`, both included.
    Between {
        /// The lowest value taken.
        min: Bound,
        /// The highest value taken.
        max: Bound,
    },
    /// Below `min` or above `max`.
    NotBetween {
        /// The lowest value refused.
        min: Bound,
        /// The highest value refused.
        max: Bound,
    },
    /// Equal to the value.
    Equal(Bound),
    /// Not equal to the value.
    NotEqual(Bound),
    /// Below the value.
    LessThan(Bound),
    /// Below or equal to the value.
    LessThanOrEqual(Bound),
    /// Above the value.
    GreaterThan(Bound),
    /// Above or equal to the value.
    GreaterThanOrEqual(Bound),
}

/// The greatest magnitude of an integer a cell holds exactly: 2^53.
const EXACT: u64 = 1 << 53;

impl Comparison {
    /// The value of `operator`, the first value compared with, and the second
    /// when the operator takes two.
    pub(crate) fn parts(&self) -> (&'static str, &Bound, Option<&Bound>) {
        match self {
            Self::Between { min, max } => ("between", min, Some(max)),
            Self::NotBetween { min, max } => ("notBetween", min, Some(max)),
            Self::Equal(value) => ("equal", value, None),
            Self::NotEqual(value) => ("notEqual", value, None),
            Self::LessThan(value) => ("lessThan", value, None),
            Self::LessThanOrEqual(value) => ("lessThanOrEqual", value, None),
            Self::GreaterThan(value) => ("greaterThan", value, None),
            Self::GreaterThanOrEqual(value) => ("greaterThanOrEqual", value, None),
        }
    }
}

impl Bound {
    /// The text the value is written as in a formula of a workbook that
    /// counts dates in `system`, with the number it stands for; a formula is
    /// returned as given, with no number.
    ///
    /// # Errors
    ///
    /// [`CellValueReason::NotFinite`], [`CellValueReason::InexactInteger`] or
    /// [`CellValueReason::DateOutOfRange`].
    pub(crate) fn written(
        &self,
        system: DateSystem,
    ) -> Result<(String, Option<f64>), CellValueReason> {
        let value = match self {
            Self::Integer(value) if value.unsigned_abs() > EXACT => {
                return Err(CellValueReason::InexactInteger);
            }
            // Exact: the arm above refuses what an `f64` would round.
            Self::Integer(value) => *value as f64,
            Self::Number(value) => *value,
            Self::Date(date) => date.serial(system).ok_or(CellValueReason::DateOutOfRange)?,
            Self::DateTime(value) => value
                .serial(system)
                .ok_or(CellValueReason::DateOutOfRange)?,
            Self::Time(time) => time.serial(),
            Self::Formula(formula) => return Ok((formula.clone(), None)),
        };
        let text = number_text(value).map_err(|_| CellValueReason::NotFinite)?;
        Ok((text, Some(value)))
    }
}
