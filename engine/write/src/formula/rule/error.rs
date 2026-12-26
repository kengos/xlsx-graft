//! [`RuleFormulaError`]: why the formula of a data validation or
//! conditional format rule cannot be written.

use crate::formula::FormulaError;
use thiserror::Error;

/// Why [`prepare_rule`](super::prepare_rule) refuses a formula: a form the
/// specifications forbid in a rule's formula, or
/// ([`RuleFormulaError::ThresholdOtherSheet`]) one the engine does not write;
/// never a problem in a workbook.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RuleFormulaError {
    /// [`prepare`](crate::formula::prepare) refuses the formula, or the
    /// formula with the sheet names added is past
    /// [`MAX_FORMULA_UNITS`](crate::formula::MAX_FORMULA_UNITS).
    #[error(transparent)]
    Formula(FormulaError),
    /// The formula is empty, or whitespace alone.
    #[error("the formula of a rule is empty, or whitespace alone")]
    Empty,
    /// The formula refers to another workbook, or is a DDE link.
    #[error("the formula of a rule cannot refer to another workbook or hold a DDE link")]
    OtherWorkbook,
    /// The formula holds a reference to a range of sheets.
    #[error("the formula of a rule cannot refer to a range of sheets (Sheet1:Sheet3!A1)")]
    ThreeDReference,
    /// The formula holds a structured reference.
    #[error("the formula of a rule cannot hold a structured reference (Table1[a])")]
    StructuredReference,
    /// The formula holds an array constant.
    #[error("the formula of a rule cannot hold an array constant ({{1,2}})")]
    ArrayConstant,
    /// The formula holds a `,` outside the arguments of a function.
    #[error(
        "the formula of a rule cannot hold the union operator ',' outside the arguments of a function"
    )]
    UnionOperator,
    /// The formula holds whitespace between two values.
    #[error(
        "the formula of a rule cannot hold the intersection operator, whitespace between two values"
    )]
    IntersectionOperator,
    /// The formula holds a `!` that ends no sheet name, has whitespace
    /// directly before it, or is not followed directly by a reference, a name
    /// or `#REF!`. It is also this error when a call right after a sheet name
    /// has a `(` that is never closed (`Sheet1!SUM(A1`; no other unclosed
    /// parenthesis is), when a name with a function prefix after a sheet name
    /// has no `(` (`Sheet1!_xlfn.X`), and when a sheet name directly follows
    /// a name or a number (`X'Sheet1'!A1`).
    #[error(
        "the formula holds a '!' that ends no sheet name, has whitespace directly before it, or is not followed directly by a reference, a name or #REF!, or is followed by a function call that is never closed or a prefixed function name with no '('; and a sheet name must not directly follow a name or a number"
    )]
    StrayBang,
    /// A threshold of a color scale, data bar or icon set has a formula that
    /// names a sheet, the rule's own sheet included.
    #[error(
        "a threshold of a color scale, data bar or icon set has a formula that names a sheet, the rule's own sheet included; the engine does not write such a threshold"
    )]
    ThresholdOtherSheet,
    /// A data validation formula names a LET or LAMBDA parameter, and a
    /// formula of its rule names a sheet, the rule's own sheet included.
    #[error(
        "when a formula of a rule names a sheet, the rule's own sheet included, a data validation formula cannot name a LET or LAMBDA parameter"
    )]
    LambdaParameter,
    /// In a formula of a rule where a formula names a sheet, the rule's own
    /// sheet included, columns or rows are written with whitespace around
    /// their `:`, or a `:` outside the arguments of a function does not join,
    /// with no whitespace around it, the two cells of one range or two columns
    /// or rows; or a `:` right before a sheet name, the rule's own added
    /// included, follows a name or a cell that has no sheet name directly
    /// before it (`Items:'Sheet1'!A1`).
    #[error(
        "when a formula of a rule names a sheet, the rule's own sheet included, columns or rows cannot have whitespace around their ':', and a ':' outside the arguments of a function must join, with no whitespace around it, the two cells of one range or two columns or rows; and a ':' right before a sheet name cannot follow a name or a cell that has no sheet name directly before it"
    )]
    RangeOperator,
    /// The formula of a list uses cells and is not one reference alone, and a
    /// formula of its rule names a sheet, the rule's own sheet included.
    #[error(
        "when a formula of a rule names a sheet, the rule's own sheet included, a list formula that uses cells must be one reference alone"
    )]
    ListNotReference,
    /// The formula is a range of two cells (`A1:A1` included), of columns or
    /// of rows and nothing else, and a formula of its rule names a sheet, the
    /// rule's own sheet included.
    #[error(
        "when a formula of a rule names a sheet, the rule's own sheet included, a formula of the rule cannot be a range alone"
    )]
    OtherSheetRange,
}
