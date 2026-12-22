//! A bound of a data validation or a conditional format: a JSON number or an
//! object with one tag, in the form the key it is the value of takes.

use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use xlsx_graft_diagnostics::OpReason;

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

/// What a number of a bound may be.
#[derive(Clone, Copy)]
pub(super) enum Number {
    /// An integer.
    Integer,
    /// An integer of 0 or more.
    Length,
    /// Any number.
    Decimal,
    /// A number from 0 to 100.
    Percent,
}

impl Number {
    /// The hint of a value of the `number` tag that is not such a number.
    fn hint(self) -> &'static str {
        match self {
            Self::Integer | Self::Length => "an integer",
            Self::Decimal | Self::Percent => "a number",
        }
    }
}

/// The forms a bound may take: the numbers it may be (when it may be one),
/// the tags besides `number` it may have, and the hint of a value that is
/// none of them.
pub(super) struct Form {
    number: Option<Number>,
    tags: &'static [TagKind],
    hint: &'static str,
}

/// The bound of a `whole` data validation.
pub(super) const WHOLE: Form = Form {
    number: Some(Number::Integer),
    tags: &[TagKind::Formula],
    hint: "an integer or {\"formula\"}",
};

/// The bound of a `decimal` data validation.
pub(super) const DECIMAL: Form = Form {
    number: Some(Number::Decimal),
    tags: &[TagKind::Formula],
    hint: "a number or {\"formula\"}",
};

/// The bound of a `textLength` data validation.
pub(super) const TEXT_LENGTH: Form = Form {
    number: Some(Number::Length),
    tags: &[TagKind::Formula],
    hint: "an integer of 0 or more or {\"formula\"}",
};

/// The bound of a `date` data validation.
pub(super) const DATE: Form = Form {
    number: None,
    tags: &[TagKind::Date, TagKind::DateTime, TagKind::Formula],
    hint: "{\"date\"}, {\"datetime\"} or {\"formula\"}",
};

/// The bound of a `time` data validation.
pub(super) const TIME: Form = Form {
    number: None,
    tags: &[TagKind::Time, TagKind::Formula],
    hint: "{\"time\"} or {\"formula\"}",
};

/// The bound of a `cellIs` conditional format.
pub(super) const CELL_IS: Form = Form {
    number: Some(Number::Decimal),
    tags: &[
        TagKind::String,
        TagKind::Date,
        TagKind::Time,
        TagKind::DateTime,
        TagKind::Formula,
    ],
    hint: "a number or an object with one tag",
};

/// The value of a point of the type `number`.
pub(super) const POINT_NUMBER: Form = DECIMAL;

/// The value of a point of the type `percent` or `percentile`.
pub(super) const POINT_PERCENT: Form = Form {
    number: Some(Number::Percent),
    tags: &[TagKind::Formula],
    hint: "a number or {\"formula\"}",
};

/// The value of a point of the type `formula`.
pub(super) const POINT_FORMULA: Form = Form {
    number: None,
    tags: &[TagKind::Formula],
    hint: "{\"formula\"}",
};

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
