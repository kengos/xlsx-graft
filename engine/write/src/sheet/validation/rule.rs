//! [`ValidationRule`]: a data validation rule as the caller states it.

use super::{DataValidationError, ValidationText};
use crate::sheet::{Comparison, Sqref};

/// A data validation rule of a sheet, which
/// [`DataValidation::new`](crate::sheet::DataValidation::new) checks.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationRule {
    /// The cells the rule applies to.
    pub sqref: Sqref,
    /// What a cell of the rule may hold.
    pub kind: ValidationKind,
    /// Whether an empty cell is taken.
    pub allow_blank: bool,
    /// The message shown when a cell of the rule is selected.
    pub prompt: Option<Prompt>,
    /// The message shown when a value the rule does not take is entered.
    /// With `None`, Excel takes the value and shows nothing.
    pub alert: Option<Alert>,
}

/// What a cell of a rule may hold.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ValidationKind {
    /// A whole number: the bounds are [`Bound::Integer`](crate::sheet::Bound)
    /// or formulas.
    Whole(Comparison),
    /// A number: the bounds are integers, numbers or formulas.
    Decimal(Comparison),
    /// A date: the bounds are dates, date-times or formulas.
    Date(Comparison),
    /// A time of day: the bounds are times or formulas.
    Time(Comparison),
    /// Text of a length: the bounds are integers of 0 or more, or formulas.
    TextLength(Comparison),
    /// One value of a list.
    List {
        /// Where the values come from.
        source: ListSource,
        /// Whether the cell shows the arrow that opens the list.
        dropdown: bool,
    },
    /// What the formula, written without `=`, is true for.
    Custom(String),
}

/// The values of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListSource {
    /// The values themselves: none empty, none with a `,`, and at most 255
    /// UTF-16 code units with a `,` between two.
    Values(Vec<String>),
    /// A formula without `=` that gives the values (`$A$1:$A$9`,
    /// `Lists!$A$1:$A$20`, a defined name).
    Formula(String),
}

/// The message shown when a cell of a rule is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// The title, at most 32 UTF-16 code units.
    pub title: Option<String>,
    /// The message, at most 255 UTF-16 code units.
    pub message: String,
}

/// The message shown when a value a rule does not take is entered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    /// Whether the value can still be entered.
    pub style: AlertStyle,
    /// The title, at most 32 UTF-16 code units.
    pub title: Option<String>,
    /// The message, at most 224 UTF-16 code units; with `None`, Excel shows
    /// its own.
    pub message: Option<String>,
}

/// How an alert treats the value entered (ST_DataValidationErrorStyle,
/// ECMA-376-1:2016 §18.18.18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertStyle {
    /// The value is refused.
    Stop,
    /// The user is warned and may keep the value.
    Warning,
    /// The user is told and may keep the value.
    Information,
}

impl ValidationRule {
    /// The error of the first title or message that is longer than Excel
    /// takes ([MS-OI29500] §2.1.613): the prompt's title, the prompt, the
    /// alert's title, then the alert.
    pub(super) fn refuse_long_texts(&self) -> Result<(), DataValidationError> {
        let (prompt, alert) = (self.prompt.as_ref(), self.alert.as_ref());
        let texts = [
            (
                ValidationText::PromptTitle,
                prompt.and_then(|p| p.title.as_deref()),
                32,
            ),
            (
                ValidationText::Prompt,
                prompt.map(|p| p.message.as_str()),
                255,
            ),
            (
                ValidationText::AlertTitle,
                alert.and_then(|a| a.title.as_deref()),
                32,
            ),
            (
                ValidationText::Alert,
                alert.and_then(|a| a.message.as_deref()),
                224,
            ),
        ];
        texts.into_iter().try_for_each(|(text, value, limit)| {
            let units = value.map_or(0, |value| value.encode_utf16().count());
            if units > limit {
                return Err(DataValidationError::TextTooLong { text, units, limit });
            }
            Ok(())
        })
    }
}
