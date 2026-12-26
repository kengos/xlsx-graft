//! [`prepared`]: makes the engine's `DataValidation` from a `dataValidation`
//! op, for a sheet the session added and for a sheet the workbook had.
//! `validation/fault.rs` says what each error of the engine is as a [`Stop`].

mod fault;

use crate::write::content_op::{
    Alert, AlertStyle, Bound, Comparison, ListSource, Operands, Operator, ValidationKind,
    ValidationOp,
};
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_write::sheet as engine;
use xlsx_graft_write::sheet::{DataValidation, Sqref, ValidationRule};

pub(in crate::write) use fault::{of_sheet, of_write};

/// The data validation of the op `run`, `op`, for the sheet `sheet` of a
/// workbook that counts dates in `system`. The sheet names in its formulas are
/// the ones the sheets have at the op: later renames and deletes are written
/// into the formulas when the workbook is saved.
///
/// # Errors
///
/// The `Stop` of a bound or a formula the engine refuses.
pub(in crate::write) fn prepared(
    run: &Run<'_>,
    op: &ValidationOp,
    sheet: &str,
    system: DateSystem,
) -> Result<DataValidation, Stop> {
    DataValidation::new(&rule(op), sheet, system)
        .map(|rule| rule.added_after(run.changes, run.line))
        .map_err(|error| fault::of_rule(run, &op.kind, &error))
}

/// The rule of the engine that `op` states.
fn rule(op: &ValidationOp) -> ValidationRule {
    ValidationRule {
        sqref: Sqref::from(op.range),
        kind: kind(&op.kind),
        allow_blank: op.allow_blank,
        prompt: op.prompt.as_ref().map(|prompt| engine::Prompt {
            title: prompt.title.clone(),
            message: prompt.message.clone(),
        }),
        alert: alert(&op.alert),
    }
}

fn kind(kind: &ValidationKind) -> engine::ValidationKind {
    match kind {
        ValidationKind::Whole(found) => engine::ValidationKind::Whole(comparison(found)),
        ValidationKind::Decimal(found) => engine::ValidationKind::Decimal(comparison(found)),
        ValidationKind::Date(found) => engine::ValidationKind::Date(comparison(found)),
        ValidationKind::Time(found) => engine::ValidationKind::Time(comparison(found)),
        ValidationKind::TextLength(found) => engine::ValidationKind::TextLength(comparison(found)),
        ValidationKind::List { source, dropdown } => engine::ValidationKind::List {
            source: match source {
                ListSource::Values(values) => engine::ListSource::Values(values.clone()),
                ListSource::Formula(formula) => engine::ListSource::Formula(formula.clone()),
            },
            dropdown: *dropdown,
        },
        ValidationKind::Custom(formula) => engine::ValidationKind::Custom(formula.clone()),
    }
}

/// The comparison of the engine that `found` states. An operator of two bounds
/// comes with [`Operands::Two`], and one of one bound with [`Operands::One`].
fn comparison(found: &Comparison) -> engine::Comparison {
    let operator = found.operator;
    match &found.operands {
        Operands::Two { min, max } => {
            let (min, max) = (bound(min), bound(max));
            match operator {
                Operator::NotBetween => engine::Comparison::NotBetween { min, max },
                _ => engine::Comparison::Between { min, max },
            }
        }
        Operands::One(value) => {
            let value = bound(value);
            match operator {
                Operator::NotEqual => engine::Comparison::NotEqual(value),
                Operator::LessThan => engine::Comparison::LessThan(value),
                Operator::LessThanOrEqual => engine::Comparison::LessThanOrEqual(value),
                Operator::GreaterThan => engine::Comparison::GreaterThan(value),
                Operator::GreaterThanOrEqual => engine::Comparison::GreaterThanOrEqual(value),
                _ => engine::Comparison::Equal(value),
            }
        }
    }
}

fn bound(found: &Bound) -> engine::Bound {
    match found {
        Bound::Integer(value) => engine::Bound::Integer(*value),
        Bound::Number(value) => engine::Bound::Number(*value),
        Bound::Date(value) => engine::Bound::Date(*value),
        Bound::Time(value) => engine::Bound::Time(*value),
        Bound::DateTime(value) => engine::Bound::DateTime(*value),
        // No form of a bound of a data validation takes a string.
        Bound::Formula(text) | Bound::Text(text) => engine::Bound::Formula(text.clone()),
    }
}

/// The alert of the engine that `alert` states: none for `show: false`.
fn alert(alert: &Alert) -> Option<engine::Alert> {
    match alert {
        Alert::Hidden => None,
        Alert::Shown {
            style,
            title,
            message,
        } => Some(engine::Alert {
            style: match style {
                AlertStyle::Stop => engine::AlertStyle::Stop,
                AlertStyle::Warning => engine::AlertStyle::Warning,
                AlertStyle::Information => engine::AlertStyle::Information,
            },
            title: title.clone(),
            message: message.clone(),
        }),
    }
}
