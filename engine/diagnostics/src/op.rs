//! The message of `op_invalid`. The message of `op_refused` is in
//! `op/refused.rs`, and the reasons are in `reason/op.rs` and
//! `reason/refusal.rs`.

use crate::{Echo, OpReason, OptionalNumber};

pub(crate) use refused::refused_message;

mod refused;

/// The message of `op_invalid` for `reason`, with `hint` as the reason
/// defines it and `op` the name the line writes for its op. Where the op is,
/// is the diagnostic's location.
pub(crate) fn invalid_message(
    reason: OpReason,
    op: &Echo,
    hint: &Echo,
    max: OptionalNumber,
) -> String {
    match reason {
        OpReason::TooLarge => format!("the line is longer than the {hint} bytes an op may take"),
        OpReason::ValuesTooMany => {
            format!(
                "the op `{op}` holds more than the {hint} values an op may (for a `rows` op, the values in its `rows` and `columns` are not counted)"
            )
        }
        OpReason::Malformed => format!("the line is not JSON ({hint})"),
        OpReason::NotObject => String::from("the op is not a JSON object"),
        OpReason::Required => format!("the op has no `{hint}`"),
        OpReason::UnknownKey if hint.as_str().is_empty() => {
            String::from("the op has a key it does not take")
        }
        OpReason::UnknownKey => {
            format!("the op has a key it does not take; did you mean `{hint}`?")
        }
        OpReason::WrongType => format!("the op has a value that is not {hint}"),
        OpReason::OutOfRange => {
            format!("the op has a value that is out of range; it must be {hint}")
        }
        OpReason::NotDate => format!("the op has a date that is not written as {hint}"),
        OpReason::UnknownValue if hint.as_str().is_empty() => {
            format!("a value of the op `{op}` is not one its key takes")
        }
        OpReason::UnknownValue => {
            format!("a value of the op `{op}` is not one its key takes; did you mean `{hint}`?")
        }
        OpReason::MissingOpen if hint.as_str().is_empty() => {
            String::from("the session does not start with a `create` or `open` op")
        }
        OpReason::MissingOpen => format!(
            "the session does not start with a `create` or `open` op; did you mean `{hint}`?"
        ),
        OpReason::OpenNotFirst => {
            String::from("`create` and `open` may only be the first op of a session")
        }
        OpReason::MissingSave => String::from("the session ends without a `save` op"),
        OpReason::LineAfterSave => {
            String::from("an op follows `save`, which is the last op of a session")
        }
        OpReason::InputGiven => {
            String::from("`create` makes a new workbook, but an input workbook was given")
        }
        OpReason::InputMissing => String::from(
            "`open` edits an input workbook, but none was given, or the path or the data given is \
             empty",
        ),
        OpReason::CreatedOnOpen => String::from(
            "`properties.created` is set on an opened workbook, whose created date is kept",
        ),
        OpReason::NoSheetAdded => {
            format!("the created workbook has no sheet yet; `{hint}` must add one before this op")
        }
        OpReason::StyleNameTaken => {
            String::from("the style name is already declared by an earlier `style` op")
        }
        OpReason::NotColor => format!("the op has a color that is not written as {hint}"),
        OpReason::StyleUndeclared => {
            String::from("the op names a style that no earlier `style` op declared")
        }
        OpReason::TagsTooMany => String::from("a cell has more than one tag"),
        OpReason::ValueTextInvalid => format!("the op has a text that is not written as {hint}"),
        OpReason::InexactInteger => String::from(
            "the op has an integer past 2^53 in absolute value, which a number cell cannot hold exactly",
        ),
        OpReason::SingleCellRange => {
            String::from("the range covers one cell, and a merged range covers more than one")
        }
        OpReason::NotCellReference => {
            String::from("the op has a value that is not a cell reference such as `B3`")
        }
        OpReason::NotRange => {
            String::from("the op has a value that is not a range of cells such as `A1:B2`")
        }
        OpReason::NotColumns => String::from(
            "the op has a value that is not a column or a range of columns such as `B` or `B:D`",
        ),
        OpReason::NotSalt => format!("the op has a salt that is not {hint}"),
        OpReason::FormulaLeadingEquals => String::from(
            "the formula starts with '=', which a workbook does not store: write it without the '='",
        ),
        OpReason::FormulaMalformed => String::from("the formula cannot be read"),
        OpReason::FormulaPrefixUnknown => format!(
            "the compat table does not say which prefix Excel writes for `{hint}`, so the call cannot be written"
        ),
        OpReason::FormulaSpaceBeforeParen => format!(
            "Excel does not read a call written with whitespace between the name and '(' as a call: write `{hint}` with no whitespace"
        ),
        OpReason::FormulaRequiredAfterOptional => format!(
            "the LAMBDA parameter `{hint}` is required but comes after an optional one: put the optional parameters ([x]) last"
        ),
        OpReason::FormulaSpillOperator => {
            format!("the spill range operator '#' is not converted: write `{hint}(…)`")
        }
        OpReason::FormulaImplicitIntersection => {
            format!("the implicit intersection operator '@' is not converted: write `{hint}(…)`")
        }
        OpReason::FormulaTooLong => {
            format!("the formula is longer than the {max} UTF-16 code units Excel allows")
        }
        OpReason::FormulaOtherWorkbook => String::from(
            "a formula of a data validation or conditional format rule refers to another workbook or is a DDE link, which a rule cannot hold",
        ),
        OpReason::FormulaThreeDReference => String::from(
            "a formula of a rule holds a reference to a range of sheets (`Sheet1:Sheet3!A1`), which a rule cannot",
        ),
        OpReason::FormulaStructuredReference => String::from(
            "a formula of a rule holds a structured reference (`Table1[a]`), which a rule cannot: write the range",
        ),
        OpReason::FormulaArrayConstant => String::from(
            "a formula of a rule holds an array constant (`{1,2}`), which a rule cannot",
        ),
        OpReason::FormulaUnionOperator => String::from(
            "a formula of a rule holds the union operator ',' outside the arguments of a function, which a rule cannot",
        ),
        OpReason::FormulaIntersectionOperator => String::from(
            "a formula of a rule holds whitespace between two values, the intersection operator, which a rule cannot",
        ),
        OpReason::FormulaLambdaParameter => String::from(
            "a formula of a data validation rule names a LET or LAMBDA parameter, which a rule cannot when a formula of it names a sheet, the rule's own sheet included",
        ),
        OpReason::FormulaRangeOperator => String::from(
            "in a formula of a rule where a formula names a sheet, the rule's own sheet included, columns or rows are written with whitespace around their ':', or a ':' outside the arguments of a function does not join, with no whitespace around it, the two cells of one range or two columns or rows, or a ':' right before a sheet name follows a name or a cell that has no sheet name directly before it",
        ),
        OpReason::FormulaListNotReference => format!(
            "the formula of a list that names a sheet, the rule's own sheet included, uses cells, so it must be one reference alone, such as `Lists!$A$1:$A$20`; give any other formula {hint} and write that name"
        ),
        OpReason::FormulaOtherSheetRange => format!(
            "a formula of the rule is a range alone, which a rule cannot hold when a formula of it names a sheet, the rule's own sheet included: use one cell or a function of the range, or give the range {hint} and write that name"
        ),
        OpReason::ArrayNotAtCell => format!(
            "the range of an array formula must start at the cell the formula is written in, `{hint}`"
        ),
        OpReason::KeyNotForType => format!(
            "the key does not go with the rest of the op: `{hint}` is the values it is taken with, or the key it cannot be given with"
        ),
        OpReason::PointsCount => format!("the rule takes {hint} points"),
        OpReason::MinAfterMax => String::from("`min` is greater than `max`"),
        OpReason::ListValueComma => {
            String::from("a value of the list holds a comma, which separates the values of a list")
        }
        OpReason::ListValueEmpty => String::from("a value of the list is empty"),
        OpReason::ListTooLong => format!(
            "the values of the list, joined by commas, are longer than the {max} UTF-16 code units Excel allows"
        ),
    }
}

#[cfg(test)]
mod tests;
