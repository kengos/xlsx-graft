//! [`DataValidationError`]: why a data validation rule cannot be written.

use crate::formula::RuleFormulaError;
use crate::sheet::CellValueReason;
use std::fmt;
use thiserror::Error;

/// Why [`DataValidation::new`](crate::sheet::DataValidation::new) refuses a
/// rule. A reason can be added later, so a `match` needs a wildcard arm.
///
/// An `index` of a bound or a formula is 0 for `formula1` (`min`, the value
/// of a comparison, or the formula) and 1 for `formula2` (`max`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DataValidationError {
    /// A bound of a type the kind of rule does not take.
    #[error("the bound at index {index} is of a type the rule does not take")]
    BoundKind {
        /// Which bound.
        index: usize,
    },
    /// A negative integer as the length of a text.
    #[error("the bound at index {index} is a negative length of a text")]
    NegativeLength {
        /// Which bound.
        index: usize,
    },
    /// A bound whose value cannot be written.
    #[error("the bound at index {index} cannot be written: {reason}")]
    BoundValue {
        /// Which bound.
        index: usize,
        /// Why.
        reason: CellValueReason,
    },
    /// The first bound of a comparison is greater than the second, neither
    /// being a formula.
    #[error("the minimum is greater than the maximum")]
    MinAfterMax,
    /// A list of no value.
    #[error("the list has no value")]
    ListEmpty,
    /// A value of a list is the empty text.
    #[error("the list value at index {index} is empty")]
    ListValueEmpty {
        /// The position of the value in the list, from 0.
        index: usize,
    },
    /// A value of a list holds a `,`, which separates the values.
    #[error("the list value at index {index} holds a ',', which separates the values of a list")]
    ListValueComma {
        /// The position of the value in the list, from 0.
        index: usize,
    },
    /// The values of a list are longer than Excel takes.
    #[error("the list is {units} UTF-16 code units long with its commas, at most {limit}")]
    ListTooLong {
        /// The length of the values and the commas between them.
        units: usize,
        /// The most.
        limit: usize,
    },
    /// A title or message is longer than Excel takes.
    #[error("the {text} is {units} UTF-16 code units long, at most {limit}")]
    TextTooLong {
        /// Which title or message.
        text: ValidationText,
        /// Its length.
        units: usize,
        /// The most.
        limit: usize,
    },
    /// A formula [`prepare_rule`](crate::formula::prepare_rule) refuses.
    #[error("the formula at index {index} is refused: {error}")]
    Formula {
        /// Which formula.
        index: usize,
        /// Why.
        error: RuleFormulaError,
    },
}

/// A title or message of a data validation rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValidationText {
    /// The title of the prompt.
    PromptTitle,
    /// The message of the prompt.
    Prompt,
    /// The title of the alert.
    AlertTitle,
    /// The message of the alert.
    Alert,
}

impl fmt::Display for ValidationText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PromptTitle => "title of the prompt",
            Self::Prompt => "prompt message",
            Self::AlertTitle => "title of the alert",
            Self::Alert => "alert message",
        })
    }
}
