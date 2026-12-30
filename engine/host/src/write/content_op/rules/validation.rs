//! `dataValidation`: one data validation for a range. The keys the `type`
//! does not take are `key_not_for_type`, then each `type` is read as its own
//! shape says: a comparison for `whole`, `decimal`, `date`, `time` and
//! `textLength`, a list of values or a range for `list`, and a formula for
//! `custom`.

mod list;

use super::bound::{self, Form};
use super::messages::{self, Alert, Prompt};
use super::{Comparison, comparison, range, reject_foreign};
use crate::write::content_op::{ContentOp, text};
use crate::write::fields::{Object, OpFault};
use xlsx_graft_write::sheet::CellRange;

pub(in crate::write) use list::ListSource;

/// The keys a `dataValidation` op takes.
pub(in crate::write) const DATA_VALIDATION_KEYS: &[&str] = &[
    "op",
    "sheet",
    "range",
    "type",
    "operator",
    "min",
    "max",
    "value",
    "values",
    "formula",
    "allowBlank",
    "dropdown",
    "prompt",
    "alert",
];

/// What a data validation allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    Whole,
    Decimal,
    Date,
    Time,
    TextLength,
    List,
    Custom,
}

/// The types by their names, in the order the hints list them.
const TYPES: [(&str, Type); 7] = [
    ("whole", Type::Whole),
    ("decimal", Type::Decimal),
    ("date", Type::Date),
    ("time", Type::Time),
    ("textLength", Type::TextLength),
    ("list", Type::List),
    ("custom", Type::Custom),
];

/// The types that compare a cell with bounds.
const COMPARED: &[Type] = &[
    Type::Whole,
    Type::Decimal,
    Type::Date,
    Type::Time,
    Type::TextLength,
];

/// For each key that only some types take, in byte order of the keys, the
/// types that take it.
const TAKEN_BY: [(&str, &[Type]); 7] = [
    ("dropdown", &[Type::List]),
    ("formula", &[Type::List, Type::Custom]),
    ("max", COMPARED),
    ("min", COMPARED),
    ("operator", COMPARED),
    ("value", COMPARED),
    ("values", &[Type::List]),
];

/// The names of the types of a data validation.
#[cfg(test)]
pub(super) fn type_names() -> Vec<&'static str> {
    TYPES.iter().map(|(name, _)| *name).collect()
}

/// A data validation of a range.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) struct ValidationOp {
    pub(in crate::write) range: CellRange,
    pub(in crate::write) kind: ValidationKind,
    /// Whether an empty cell is accepted.
    pub(in crate::write) allow_blank: bool,
    pub(in crate::write) prompt: Option<Prompt>,
    pub(in crate::write) alert: Alert,
}

/// What a data validation allows, and the values or the formula it says so
/// with.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) enum ValidationKind {
    Whole(Comparison),
    Decimal(Comparison),
    Date(Comparison),
    Time(Comparison),
    TextLength(Comparison),
    /// A list, and whether the cell shows the arrow of its dropdown.
    List {
        source: ListSource,
        dropdown: bool,
    },
    /// A formula that must be true.
    Custom(String),
}

/// The `dataValidation` op `root` is, whose `sheet` is read already.
pub(in crate::write::content_op) fn read(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let range = range(root)?;
    let kind = root.need("type", root.enumerated("type", &TYPES)?)?;
    reject_foreign(root, kind, &TAKEN_BY, (&TYPES, &[]))?;
    let compared = |form: &Form| comparison(root, form);
    let mut body = match kind {
        Type::Whole => ValidationKind::Whole(compared(&bound::WHOLE)?),
        Type::Decimal => ValidationKind::Decimal(compared(&bound::DECIMAL)?),
        Type::Date => ValidationKind::Date(compared(&bound::DATE)?),
        Type::Time => ValidationKind::Time(compared(&bound::TIME)?),
        Type::TextLength => ValidationKind::TextLength(compared(&bound::TEXT_LENGTH)?),
        Type::List => ValidationKind::List {
            source: list::source(root)?,
            dropdown: true,
        },
        Type::Custom => ValidationKind::Custom(text(root, "formula")?.to_owned()),
    };
    // The booleans are read in byte order of their keys: `allowBlank`, then
    // `dropdown`, which only a list takes.
    let allow_blank = root.boolean("allowBlank")?.unwrap_or(true);
    if let ValidationKind::List { dropdown, .. } = &mut body {
        *dropdown = root.boolean("dropdown")?.unwrap_or(true);
    }
    let prompt = messages::prompt(root)?;
    let alert = messages::alert(root)?;
    Ok(ContentOp::DataValidation(ValidationOp {
        range,
        kind: body,
        allow_blank,
        prompt,
        alert,
    }))
}
