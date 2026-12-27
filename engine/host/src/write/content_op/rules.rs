//! The ops that add and remove data validations and conditional formats,
//! read from their JSON: `dataValidation`, `conditionalFormat`,
//! `removeDataValidation` and `removeConditionalFormat`. This file holds what
//! the readers share: the range, the comparison of an operator and its
//! bounds, the lengths of the texts and the fault of a key that does not go
//! with the `type` or the `rule` the op gives.

mod bound;
mod conditional;
mod messages;
mod points;
mod validation;

use super::text;
use crate::write::fields::{Object, OpFault};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::CellRange;

pub(in crate::write) use bound::Bound;
pub(in crate::write) use conditional::{CONDITIONAL_FORMAT_KEYS, FormatOp};
pub(in crate::write) use messages::{Alert, AlertStyle};
pub(in crate::write) use validation::{
    DATA_VALIDATION_KEYS, ListSource, ValidationKind, ValidationOp,
};

// What the tests of the sheets and of the JSON Schema of the ops build or
// compare with.
#[cfg(test)]
pub(in crate::write) use conditional::FormatRule;
#[cfg(test)]
pub(in crate::write) use messages::{ALERT_KEYS, PROMPT_KEYS};
#[cfg(test)]
pub(in crate::write) use points::POINT_KEYS;

/// The keys a `removeDataValidation` and a `removeConditionalFormat` op take.
pub(in crate::write) const REMOVE_KEYS: &[&str] = &["op", "sheet", "range"];

/// How an operator compares a cell with its bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum Operator {
    Between,
    NotBetween,
    Equal,
    NotEqual,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
}

/// The operators by their names.
pub(in crate::write) const OPERATORS: [(&str, Operator); 8] = [
    ("between", Operator::Between),
    ("notBetween", Operator::NotBetween),
    ("equal", Operator::Equal),
    ("notEqual", Operator::NotEqual),
    ("lessThan", Operator::LessThan),
    ("lessThanOrEqual", Operator::LessThanOrEqual),
    ("greaterThan", Operator::GreaterThan),
    ("greaterThanOrEqual", Operator::GreaterThanOrEqual),
];

/// The operators that take one `value`, as the hint of a `min` or a `max`
/// that an operator of one bound does not take.
const ONE_BOUND: &str =
    "equal, notEqual, lessThan, lessThanOrEqual, greaterThan, greaterThanOrEqual";

/// The bounds an operator compares with: `min` and `max` for `between` and
/// `notBetween`, one `value` for the others.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) enum Operands {
    Two { min: Bound, max: Bound },
    One(Bound),
}

/// An operator and its bounds.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) struct Comparison {
    pub(in crate::write) operator: Operator,
    pub(in crate::write) operands: Operands,
}

/// The `range` of the op: one range of cells or one cell.
pub(super) fn range(root: &Object<'_>) -> Result<CellRange, OpFault> {
    CellRange::parse(text(root, "range")?)
        .map_err(|_| OpFault::at(OpReason::NotRange, &root.child("range"), ""))
}

/// The fault of the key `key` of `root`, which does not go with what the op
/// gives; `hint` is what the reason defines.
pub(super) fn not_for_type(root: &Object<'_>, key: &str, hint: &str) -> OpFault {
    OpFault::at(OpReason::KeyNotForType, &root.child(key), hint)
}

/// The names of the kinds of a table, and, for some keys, a hint used in place
/// of the list of the names of the kinds that take the key.
pub(super) type Names<'a, T> = (&'a [(&'a str, T)], &'a [(&'a str, &'a str)]);

/// The first key of `takers` that `root` has and whose kinds do not include
/// `chosen` is a fault: `key_not_for_type`, with the names of the kinds that
/// take it (in the order of `names`) as the hint, or the hint `instead` gives
/// for the key when it has one (a list of the names would be cut by the 200
/// characters a hint may have). `takers` is in byte order of the keys, so the
/// fault is of the first key in byte order.
pub(super) fn reject_foreign<T: Copy + PartialEq>(
    root: &Object<'_>,
    chosen: T,
    takers: &[(&str, &[T])],
    (names, instead): Names<'_, T>,
) -> Result<(), OpFault> {
    for (key, kinds) in takers {
        if root.get(key).is_some() && !kinds.contains(&chosen) {
            let taking: Vec<&str> = names
                .iter()
                .filter(|(_, kind)| kinds.contains(kind))
                .map(|(name, _)| *name)
                .collect();
            let listed = taking.join(", ");
            let given = instead.iter().find(|(named, _)| named == key);
            let hint = given.map_or(listed.as_str(), |(_, hint)| *hint);
            return Err(not_for_type(root, key, hint));
        }
    }
    Ok(())
}

/// The string `key` holds, if it is there, of 1 to `most` UTF-16 code units.
pub(super) fn limited(
    root: &Object<'_>,
    key: &str,
    most: usize,
) -> Result<Option<String>, OpFault> {
    let Some(found) = root.string(key)? else {
        return Ok(None);
    };
    if (1..=most).contains(&found.encode_utf16().count()) {
        return Ok(Some(found.to_owned()));
    }
    let hint = format!("1 to {most}");
    Err(OpFault::at(OpReason::OutOfRange, &root.child(key), &hint))
}

/// The operator of `root` and the bounds it takes, each in the form `form`.
/// A key for the other kind of operator is `key_not_for_type`, with the
/// operators that take it as the hint; the bounds the operator takes are all
/// needed before any is read, and `min` is read before `max`.
fn comparison(root: &Object<'_>, form: &bound::Form) -> Result<Comparison, OpFault> {
    let operator = root.need("operator", root.enumerated("operator", &OPERATORS)?)?;
    let operands = match operator {
        Operator::Between | Operator::NotBetween => {
            if root.get("value").is_some() {
                return Err(not_for_type(root, "value", ONE_BOUND));
            }
            root.need("min", root.get("min"))?;
            root.need("max", root.get("max"))?;
            Operands::Two {
                min: root.need("min", bound::read(root, "min", form)?)?,
                max: root.need("max", bound::read(root, "max", form)?)?,
            }
        }
        _ => {
            let two = "between, notBetween";
            if let Some(key) = ["max", "min"]
                .into_iter()
                .find(|key| root.get(key).is_some())
            {
                return Err(not_for_type(root, key, two));
            }
            root.need("value", root.get("value"))?;
            Operands::One(root.need("value", bound::read(root, "value", form)?)?)
        }
    };
    Ok(Comparison { operator, operands })
}

// The readers of the `dataValidation` and `conditionalFormat` ops.
pub(super) use conditional::read as read_format;
pub(super) use validation::read as read_validation;

/// The `removeDataValidation` op `root` is.
pub(super) fn remove_data_validation(root: &Object<'_>) -> Result<super::ContentOp, OpFault> {
    range(root).map(super::ContentOp::RemoveDataValidation)
}

/// The `removeConditionalFormat` op `root` is.
pub(super) fn remove_conditional_format(root: &Object<'_>) -> Result<super::ContentOp, OpFault> {
    range(root).map(super::ContentOp::RemoveConditionalFormat)
}

/// The names an enumeration of the JSON Schema of the ops lists, as this
/// decoder takes them: `what` is the `$defs` name and the key, such as
/// `dataValidationOp/type`.
#[cfg(test)]
pub(in crate::write) fn enum_names(what: &str) -> Vec<&'static str> {
    let operators: Vec<&'static str> = OPERATORS.iter().map(|(name, _)| *name).collect();
    let (point_types, icon_sets) = points::names();
    let tables = [
        ("dataValidationOp/type", validation::type_names()),
        ("dataValidationOp/operator", operators.clone()),
        ("conditionalFormatOp/operator", operators),
        ("conditionalFormatOp/rule", conditional::rule_names()),
        ("conditionalFormatOp/period", conditional::period_names()),
        ("conditionalFormatOp/iconSet", icon_sets),
        ("rulePoint/type", point_types),
        ("ruleAlert/style", messages::style_names()),
    ];
    let found = tables.into_iter().find(|(key, _)| *key == what);
    found.map(|(_, names)| names).unwrap_or_default()
}

#[cfg(test)]
mod tests;
