//! A bound of a data validation or a conditional format: a JSON number or an
//! object with one tag, in the form the key it is the value of takes.

use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use xlsx_graft_diagnostics::OpReason;

mod form;

use form::Number;
pub(super) use form::{
    CELL_IS, DATE, DECIMAL, Form, POINT_FORMULA, POINT_NUMBER, POINT_PERCENT, TEXT_LENGTH, TIME,
    WHOLE,
};

/// What a tag of a bound says its text is. The text is kept as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum TagKind {
    Date,
    Time,
    DateTime,
    Formula,
    String,
}

/// A bound.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) enum Bound {
    /// A number: a JSON number, or the `number` tag.
    Number(f64),
    /// A tag other than `number`, with its text.
    Tag(TagKind, String),
}

/// What a tag of a bound is.
#[derive(Clone, Copy)]
enum Tag {
    Number,
    Kind(TagKind),
}

/// The tags of a bound.
const TAGS: [(&str, Tag); 6] = [
    ("number", Tag::Number),
    ("date", Tag::Kind(TagKind::Date)),
    ("time", Tag::Kind(TagKind::Time)),
    ("datetime", Tag::Kind(TagKind::DateTime)),
    ("formula", Tag::Kind(TagKind::Formula)),
    ("string", Tag::Kind(TagKind::String)),
];

/// The `wrong_type` fault at `at`, with `hint`.
fn wrong_type(at: &str, hint: &str) -> OpFault {
    OpFault::at(OpReason::WrongType, at, hint)
}

/// The bound `key` of `parent` holds, if it is there, in the form `form`.
pub(super) fn read(parent: &Object<'_>, key: &str, form: &Form) -> Result<Option<Bound>, OpFault> {
    let at = parent.child(key);
    match parent.get(key) {
        None => Ok(None),
        Some(Value::Object(_)) => parent
            .object(key)?
            .map(|object| tagged(&object, &at, form))
            .transpose(),
        Some(value) => {
            let rule = form.number.ok_or_else(|| wrong_type(&at, form.hint))?;
            number(rule, value, &at, form.hint).map(|found| Some(Bound::Number(found)))
        }
    }
}

/// The bound that the tag of `object`, which is at `at`, is: one tag, one the
/// form takes, with a value of its type.
fn tagged(object: &Object<'_>, at: &str, form: &Form) -> Result<Bound, OpFault> {
    if object.len() > 1 {
        return Err(OpFault::at(OpReason::TagsTooMany, at, ""));
    }
    object.only(&TAGS.map(|(name, _)| name))?;
    let found = TAGS
        .iter()
        .find_map(|(name, tag)| object.get(name).map(|value| (*name, *tag, value)));
    let Some((name, tag, value)) = found else {
        return Err(wrong_type(at, form.hint));
    };
    let inside = object.child(name);
    match tag {
        Tag::Number => {
            let rule = form.number.ok_or_else(|| wrong_type(at, form.hint))?;
            number(rule, value, &inside, rule.hint()).map(Bound::Number)
        }
        Tag::Kind(kind) if form.tags.contains(&kind) => value
            .as_str()
            .map(|text| Bound::Tag(kind, text.to_owned()))
            .ok_or_else(|| wrong_type(&inside, "a string")),
        Tag::Kind(_) => Err(wrong_type(at, form.hint)),
    }
}

/// The number `value`, at `at`, is under `rule`: `wrong_type` with `hint` when
/// it is not a number of that kind, and `out_of_range` when it is outside the
/// range of the rule.
fn number(rule: Number, value: &Value, at: &str, hint: &str) -> Result<f64, OpFault> {
    let whole = value.is_i64() || value.is_u64();
    let found = match rule {
        Number::Integer | Number::Length if !whole => None,
        _ => value.as_f64(),
    };
    let found = found.ok_or_else(|| wrong_type(at, hint))?;
    let range = match rule {
        Number::Length if found < 0.0 => "0 or more",
        Number::Percent if !(0.0..=100.0).contains(&found) => "0 to 100",
        _ => return Ok(found),
    };
    Err(OpFault::at(OpReason::OutOfRange, at, range))
}
