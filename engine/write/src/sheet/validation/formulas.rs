//! What the kind of a rule writes: its `type` and `operator`, and its
//! formulas, checked, with the place they go.

use super::{DataValidationError, ListSource, ValidationKind, list};
use crate::formula::{RuleFormulas, RuleUse, prepare_rule};
use crate::sheet::{Bound, Comparison};
use std::{iter, slice};
use xlsx_graft_cell::DateSystem;

/// What the kind of a rule writes.
pub(super) struct Written {
    /// The value of `type`.
    pub(super) type_name: &'static str,
    /// The value of `operator`, `None` when the attribute is not written.
    pub(super) operator: Option<&'static str>,
    /// Whether a list shows its arrow; `None` for a rule that is no list.
    pub(super) dropdown: Option<bool>,
    /// The formulas, `formula1` first.
    pub(super) formulas: RuleFormulas,
}

/// What `kind` writes in a rule of the sheet `sheet` of a workbook that counts
/// dates in `system`.
///
/// # Errors
///
/// The errors of the bounds, the values of a list and the formulas.
pub(super) fn of(
    kind: &ValidationKind,
    sheet: &str,
    system: DateSystem,
) -> Result<Written, DataValidationError> {
    let compared = |type_name, comparison: &Comparison, takes: Takes| {
        let (operator, formulas) = compare(comparison, takes, sheet, system)?;
        Ok(Written {
            type_name,
            operator,
            dropdown: None,
            formulas,
        })
    };
    match kind {
        ValidationKind::Whole(comparison) => compared("whole", comparison, |bound, index| {
            of_type(matches!(bound, Bound::Integer(_)), index)
        }),
        ValidationKind::Decimal(comparison) => compared("decimal", comparison, |bound, index| {
            of_type(matches!(bound, Bound::Integer(_) | Bound::Number(_)), index)
        }),
        ValidationKind::Date(comparison) => compared("date", comparison, |bound, index| {
            of_type(matches!(bound, Bound::Date(_) | Bound::DateTime(_)), index)
        }),
        ValidationKind::Time(comparison) => compared("time", comparison, |bound, index| {
            of_type(matches!(bound, Bound::Time(_)), index)
        }),
        ValidationKind::TextLength(comparison) => compared("textLength", comparison, length),
        ValidationKind::List { source, dropdown } => Ok(Written {
            type_name: "list",
            operator: None,
            dropdown: Some(*dropdown),
            formulas: match source {
                ListSource::Values(values) => RuleFormulas::Plain(vec![list::formula(values)?]),
                ListSource::Formula(formula) => {
                    prepare(slice::from_ref(formula), sheet, RuleUse::ListSource)?
                }
            },
        }),
        ValidationKind::Custom(formula) => Ok(Written {
            type_name: "custom",
            operator: None,
            dropdown: None,
            formulas: prepare(slice::from_ref(formula), sheet, RuleUse::ValidationFormula)?,
        }),
    }
}

/// Refuses a bound that is no formula, given with its index, when the kind of
/// the rule does not take it.
type Takes = fn(&Bound, usize) -> Result<(), DataValidationError>;

/// [`DataValidationError::BoundKind`] for the bound at `index` unless `taken`.
fn of_type(taken: bool, index: usize) -> Result<(), DataValidationError> {
    if taken {
        Ok(())
    } else {
        Err(DataValidationError::BoundKind { index })
    }
}

/// The bounds the length of a text takes: integers of 0 or more.
/// [`DataValidationError::NegativeLength`] for a negative integer,
/// [`DataValidationError::BoundKind`] for a bound that is no integer.
fn length(bound: &Bound, index: usize) -> Result<(), DataValidationError> {
    match bound {
        Bound::Integer(..0) => Err(DataValidationError::NegativeLength { index }),
        _ => of_type(matches!(bound, Bound::Integer(_)), index),
    }
}

/// The value of `operator` in a `dataValidation` element, `None` for
/// `between`, which is the value of its absent attribute.
fn written_operator(operator: &'static str) -> Option<&'static str> {
    Some(operator).filter(|&name| name != "between")
}

/// The `operator` and the formulas of `comparison`, whose bounds are formulas
/// or values `takes` accepts, in a rule of the sheet `sheet`.
fn compare(
    comparison: &Comparison,
    takes: Takes,
    sheet: &str,
    system: DateSystem,
) -> Result<(Option<&'static str>, RuleFormulas), DataValidationError> {
    let (operator, first, second) = comparison.parts();
    let texts = texts(first, second, takes, system)?;
    let formulas = prepare(&texts, sheet, RuleUse::ValidationFormula)?;
    Ok((written_operator(operator), formulas))
}

/// The texts of the bounds `first` and `second` of a comparison, each a
/// formula or a value `takes` accepts, `formula1` first.
///
/// # Errors
///
/// The error of `takes` or [`DataValidationError::BoundValue`] for the first
/// bound that fails, then [`DataValidationError::MinAfterMax`].
fn texts(
    first: &Bound,
    second: Option<&Bound>,
    takes: Takes,
    system: DateSystem,
) -> Result<Vec<String>, DataValidationError> {
    let mut texts = Vec::new();
    let mut numbers = Vec::new();
    for (index, bound) in iter::once(first).chain(second).enumerate() {
        if !matches!(bound, Bound::Formula(_)) {
            takes(bound, index)?;
        }
        let (text, number) = bound
            .written(system)
            .map_err(|reason| DataValidationError::BoundValue { index, reason })?;
        texts.push(text);
        numbers.extend(number);
    }
    // Two numbers only when both bounds of a range are values.
    if matches!(numbers.as_slice(), [min, max] if min > max) {
        return Err(DataValidationError::MinAfterMax);
    }
    Ok(texts)
}

/// [`prepare_rule`], its refusal made a [`DataValidationError`].
fn prepare(
    formulas: &[String],
    sheet: &str,
    used: RuleUse,
) -> Result<RuleFormulas, DataValidationError> {
    let formulas: Vec<&str> = formulas.iter().map(String::as_str).collect();
    prepare_rule(&formulas, sheet, used).map_err(|refused| DataValidationError::Formula {
        index: refused.index,
        error: refused.error,
    })
}
