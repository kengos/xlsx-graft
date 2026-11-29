//! [`FormulaError`]: why a formula cannot be prepared for writing.

use thiserror::Error;
use xlsx_graft_formula::MalformedReason;

/// The phrase the message of a `Malformed` error uses for `reason`.
fn describe(reason: &MalformedReason) -> &'static str {
    match reason {
        MalformedReason::UndecodableEscape => {
            "an _xHHHH_ escape whose code is a surrogate (D800 to DFFF)"
        }
        MalformedReason::UpperCaseEscape => "an escape written _XHHHH_ with an upper-case X",
        MalformedReason::UnclosedString => "a string with no closing quote",
        MalformedReason::UnclosedSheetName => "a quoted sheet name with no closing quote",
        MalformedReason::UnclosedBracket => "brackets with no closing ]",
        MalformedReason::BracketsTooDeep => "brackets nested too deep",
        MalformedReason::UnknownCharacter => "a character no token starts with",
        MalformedReason::StraySheetName => "a quoted sheet name with no ! or | after it",
    }
}

/// Why [`prepare`](super::prepare) refuses a formula: the caller's mistake,
/// never a problem in a workbook. The messages of `LeadingEquals`,
/// `SpillOperator` and `ImplicitIntersection` name the form to write instead.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum FormulaError {
    /// The formula starts with `=`. A workbook stores a formula without it.
    #[error(
        "the formula starts with '=', which a workbook does not store: write it without the '='"
    )]
    LeadingEquals,
    /// The formula cannot be read: the first place the reader reports.
    #[error("the formula cannot be read: {}", describe(.reason))]
    Malformed {
        /// Why the reader could not read it.
        reason: MalformedReason,
    },
    /// The formula calls a function whose prefix the table does not say, so
    /// the engine cannot write how Excel writes its name.
    #[error("the compat table does not say which prefix Excel writes for {name}")]
    PrefixUnknown {
        /// The function's name, in upper case, without its prefixes.
        name: String,
    },
    /// The formula holds the spill range operator `#` (`A1#`). Write
    /// `ANCHORARRAY(A1)`.
    #[error("the spill range operator '#' is not converted: write ANCHORARRAY(…)")]
    SpillOperator,
    /// The formula holds the implicit intersection operator `@`. Write
    /// `SINGLE(…)`.
    #[error("the implicit intersection operator '@' is not converted: write SINGLE(…)")]
    ImplicitIntersection,
    /// The formula, with the prefixes added, is longer than
    /// [`MAX_FORMULA_UNITS`](super::MAX_FORMULA_UNITS) UTF-16 code units.
    #[error("the formula is {units} UTF-16 code units long, past the 8,192 Excel allows")]
    TooLong {
        /// The length of the formula to write, in UTF-16 code units.
        units: usize,
    },
}
