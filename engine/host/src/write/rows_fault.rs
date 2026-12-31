//! What a fault of the JSON of rows or of a cell ([`RowsJsonError`]) is as an
//! `op_invalid`: the reason, the place in the op as a JSON Pointer, and the
//! hint.

use super::fields::{OpFault, token};
use crate::rows::cell::CellFault;
use crate::rows::{JsonAt, RowsJsonError, RowsJsonReason, ValueForm};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::formula::{FormulaError, MAX_FORMULA_UNITS};

/// The fault of a batch of rows, the JSON of a `rows` op, that `error` says.
pub(super) fn of(error: &RowsJsonError) -> OpFault {
    let form = match error.at {
        JsonAt::Cell { form, .. } => form,
        _ => ValueForm::Other,
    };
    let (reason, hint) = describe(&error.reason, form);
    OpFault::at(reason, &pointer(error), &hint).with_max(max_of(&error.reason))
}

/// The fault of the cell of a `cell` op, which is the JSON of the op without
/// its `op`, `sheet`, `at` and `replaceFormat`, that `fault` says. The place is
/// a key of the op.
pub(super) fn of_cell(fault: &CellFault) -> OpFault {
    let (reason, hint) = describe(&fault.reason, fault.form);
    let pointer = match (&fault.reason, fault.key) {
        (RowsJsonReason::UnknownKey(key), _) => format!("/{}", token(key)),
        (RowsJsonReason::StyleName(_), _) => String::from("/style"),
        (_, Some(key)) => format!("/{key}"),
        _ => String::new(),
    };
    OpFault::at(reason, &pointer, &hint).with_max(max_of(&fault.reason))
}

/// The most `reason` allows, for the reasons that have one: the UTF-16 code
/// units of a formula.
fn max_of(reason: &RowsJsonReason) -> Option<u64> {
    let too_long = matches!(
        reason,
        RowsJsonReason::Formula(FormulaError::TooLong { .. })
    );
    too_long.then_some(MAX_FORMULA_UNITS as u64)
}

/// The reason and the hint of `reason`. `form` is how the cell's type writes a
/// value, for a text that is not one. The keys the JSON of rows takes are
/// all in lower case, so a key written in snake_case has no spelling to be
/// taken for and the hint of an unknown key is empty.
fn describe(reason: &RowsJsonReason, form: ValueForm) -> (OpReason, String) {
    let hint = |text: &str| text.to_owned();
    match reason {
        RowsJsonReason::NotJson(column) => (OpReason::Malformed, format!("column {column}")),
        RowsJsonReason::NotObject => (OpReason::NotObject, hint("")),
        RowsJsonReason::MissingKey(key) => (OpReason::Required, hint(key)),
        RowsJsonReason::UnknownKey(_) => (OpReason::UnknownKey, hint("")),
        RowsJsonReason::NotArray => (OpReason::WrongType, hint("an array")),
        RowsJsonReason::RowNumber | RowsJsonReason::RowAfterLast => {
            (OpReason::OutOfRange, hint("1 to 1048576"))
        }
        RowsJsonReason::RowHeight => (OpReason::OutOfRange, hint("0 to 409")),
        RowsJsonReason::ColumnType(_) => (OpReason::UnknownValue, hint("")),
        RowsJsonReason::StyleName(_) => (OpReason::StyleUndeclared, hint("")),
        RowsJsonReason::TagCount => (OpReason::TagsTooMany, hint("")),
        RowsJsonReason::Mismatch { expected, .. } => (OpReason::WrongType, hint(expected.name())),
        RowsJsonReason::Value(_) => (OpReason::ValueTextInvalid, hint(form_hint(form))),
        RowsJsonReason::InexactInteger => (OpReason::InexactInteger, hint("")),
        RowsJsonReason::TooManyCells => (OpReason::OutOfRange, hint("16384")),
        RowsJsonReason::Formula(error) => formula_reason(error),
        RowsJsonReason::ResultType { .. } => {
            (OpReason::WrongType, hint("a number, a string or a boolean"))
        }
        RowsJsonReason::ArrayRange => (OpReason::NotRange, hint("")),
        RowsJsonReason::ArrayNotAtCell(at) => (OpReason::ArrayNotAtCell, at.to_string()),
    }
}

/// The reason and the hint of a formula that `prepare` refuses: the name of the
/// function or parameter the error is about, or what to write instead.
fn formula_reason(error: &FormulaError) -> (OpReason, String) {
    match error {
        FormulaError::LeadingEquals => (OpReason::FormulaLeadingEquals, String::new()),
        FormulaError::PrefixUnknown { name } => (OpReason::FormulaPrefixUnknown, name.clone()),
        FormulaError::SpaceBeforeParen { name } => {
            (OpReason::FormulaSpaceBeforeParen, format!("{name}("))
        }
        FormulaError::RequiredAfterOptional { name } => {
            (OpReason::FormulaRequiredAfterOptional, name.clone())
        }
        FormulaError::SpillOperator => {
            (OpReason::FormulaSpillOperator, String::from("ANCHORARRAY"))
        }
        FormulaError::ImplicitIntersection => (
            OpReason::FormulaImplicitIntersection,
            String::from("SINGLE"),
        ),
        FormulaError::TooLong { .. } => (OpReason::FormulaTooLong, String::new()),
        FormulaError::Empty => (OpReason::FormulaMalformed, String::new()),
        // `Malformed`, and any reason `FormulaError` gets later that has no
        // reason of its own here.
        _ => (OpReason::FormulaMalformed, String::new()),
    }
}

/// How a text of the form `form` is written.
fn form_hint(form: ValueForm) -> &'static str {
    match form {
        ValueForm::Date => "YYYY-MM-DD",
        ValueForm::Time => "hh:mm:ss",
        ValueForm::DateTime => "YYYY-MM-DDThh:mm:ss",
        ValueForm::Duration => "h:mm:ss",
        ValueForm::Error => "#N/A",
        ValueForm::Other => "",
    }
}

/// The place of the fault in the `rows` op, as a JSON Pointer.
fn pointer(error: &RowsJsonError) -> String {
    let key = |key: &str| format!("/{}", token(key));
    match (error.at, &error.reason) {
        (JsonAt::Root, RowsJsonReason::UnknownKey(name)) => key(name),
        (JsonAt::Root, RowsJsonReason::NotArray) => String::from("/rows"),
        (JsonAt::Root, _) => String::new(),
        (JsonAt::Columns, _) | (JsonAt::Column { .. }, RowsJsonReason::TooManyCells) => {
            String::from("/columns")
        }
        (JsonAt::Column { index }, reason) => {
            let at = format!("/columns/{index}");
            match reason {
                RowsJsonReason::UnknownKey(name) => format!("{at}{}", key(name)),
                RowsJsonReason::ColumnType(_) => format!("{at}/type"),
                RowsJsonReason::StyleName(_) => format!("{at}/style"),
                _ => at,
            }
        }
        (JsonAt::Row { index }, reason) => {
            let at = format!("/rows/{index}");
            match reason {
                RowsJsonReason::UnknownKey(name) => format!("{at}{}", key(name)),
                RowsJsonReason::RowNumber => format!("{at}/row"),
                RowsJsonReason::RowHeight => format!("{at}/height"),
                RowsJsonReason::NotArray | RowsJsonReason::TooManyCells => format!("{at}/cells"),
                _ => at,
            }
        }
        (
            JsonAt::Cell {
                row_index,
                cell_index,
                ..
            },
            _,
        ) => format!("/rows/{row_index}/cells/{cell_index}"),
    }
}

/// The place of the row `index` of `rows` when a push of it is refused: the
/// `row` it gave (`/rows/3/row`), or the row itself when it left out `row`
/// (`/rows/3`).
pub(super) fn row_pointer(index: usize, row_given: bool) -> String {
    let at = format!("/rows/{index}");
    if row_given { format!("{at}/row") } else { at }
}

#[cfg(test)]
mod tests;
