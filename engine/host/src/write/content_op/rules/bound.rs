//! A bound of a data validation or a conditional format: a JSON number or an
//! object with one tag, in the form the key it is the value of takes.

use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use xlsx_graft_cell::{Date, DateTime, Time};
use xlsx_graft_diagnostics::OpReason;

mod form;

use form::Number;
pub(super) use form::{
    CELL_IS, DATE, DECIMAL, Form, POINT_FORMULA, POINT_NUMBER, POINT_PERCENT, TEXT_LENGTH, TIME,
    WHOLE,
};

/// What a tag of a bound says its text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TagKind {
    Date,
    Time,
    DateTime,
    Formula,
    String,
}

/// A bound.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) enum Bound {
    /// A number written as an integer, of at most 2^53 in absolute value: a
    /// JSON number, or the `number` tag.
    Integer(i64),
    /// Any other number.
    Number(f64),
    /// The `date` tag.
    Date(Date),
    /// The `time` tag.
    Time(Time),
    /// The `datetime` tag.
    DateTime(DateTime),
    /// The `formula` tag, with its text as written.
    Formula(String),
    /// The `string` tag, with its text as written.
    Text(String),
}

/// 2^53: an `f64` holds every integer from -2^53 to 2^53 exactly, and not
/// every integer past it.
const EXACT: u64 = 1 << 53;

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
            number(rule, value, &at, form.hint).map(Some)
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
            number(rule, value, &inside, rule.hint())
        }
        Tag::Kind(kind) if form.tags.contains(&kind) => value
            .as_str()
            .ok_or_else(|| wrong_type(&inside, "a string"))
            .and_then(|text| written(kind, text, &inside)),
        Tag::Kind(_) => Err(wrong_type(at, form.hint)),
    }
}

/// The bound that the tag `kind` with the text `text`, at `at`, is:
/// `value_text_invalid`, with the form the text has to be written in as the
/// hint, when the text of a date, a time or a date-time is none.
fn written(kind: TagKind, text: &str, at: &str) -> Result<Bound, OpFault> {
    let invalid = |form| OpFault::at(OpReason::ValueTextInvalid, at, form);
    match kind {
        TagKind::Date => Date::from_iso(text)
            .map(Bound::Date)
            .map_err(|_| invalid("YYYY-MM-DD")),
        TagKind::Time => Time::from_iso(text)
            .map(Bound::Time)
            .map_err(|_| invalid("hh:mm:ss")),
        TagKind::DateTime => DateTime::from_iso(text)
            .map(Bound::DateTime)
            .map_err(|_| invalid("YYYY-MM-DDThh:mm:ss")),
        TagKind::Formula => Ok(Bound::Formula(text.to_owned())),
        TagKind::String => Ok(Bound::Text(text.to_owned())),
    }
}

/// The bound that the number `value`, at `at`, is under `rule`: `wrong_type`
/// with `hint` when it is not a number of that kind, `out_of_range` when it is
/// outside the range of the rule, and `inexact_integer` when it is written as
/// an integer past 2^53 in absolute value. A number written with a fraction or
/// an exponent, and an integer past the `u64` range, which `serde_json` reads
/// as an `f64`, is not such an integer.
fn number(rule: Number, value: &Value, at: &str, hint: &str) -> Result<Bound, OpFault> {
    let integer = value.is_i64() || value.is_u64();
    let found = match rule {
        Number::Integer | Number::Length if !integer => None,
        _ => value.as_f64(),
    };
    let found = found.ok_or_else(|| wrong_type(at, hint))?;
    let out = |range| Err(OpFault::at(OpReason::OutOfRange, at, range));
    match rule {
        Number::Length if found < 0.0 => return out("0 or more"),
        Number::Percent if !(0.0..=100.0).contains(&found) => return out("0 to 100"),
        _ => {}
    }
    if !integer {
        return Ok(Bound::Number(found));
    }
    let exact = value.as_i64().filter(|found| found.unsigned_abs() <= EXACT);
    exact
        .map(Bound::Integer)
        .ok_or_else(|| OpFault::at(OpReason::InexactInteger, at, ""))
}
