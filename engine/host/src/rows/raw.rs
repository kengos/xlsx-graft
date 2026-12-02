//! What a cell, a column and the keys of a row are before they are checked:
//! a value of the JSON kept as the smallest thing the checks need (a scalar's
//! value, or only the kind of an array or an object), so that a batch of rows
//! is read without a `serde_json::Value` tree. The checks are in `cell.rs`,
//! `column.rs` and `row.rs`.

use super::MAX_CELLS;
use super::error::JsonKind;
use serde_json::{Number, Value};

/// A JSON number as the parser read it: a non-negative integer, a negative
/// integer, or a floating point number (a decimal, an exponent, or an integer
/// past the `u64` range).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RawNumber {
    Pos(u64),
    Neg(i64),
    Float(f64),
}

impl RawNumber {
    /// The integer, when it fits an `i64`.
    pub(crate) fn as_i64(self) -> Option<i64> {
        match self {
            Self::Pos(number) => i64::try_from(number).ok(),
            Self::Neg(number) => Some(number),
            Self::Float(_) => None,
        }
    }

    /// The integer, when it is not negative.
    pub(crate) fn as_u64(self) -> Option<u64> {
        match self {
            Self::Pos(number) => Some(number),
            Self::Neg(_) | Self::Float(_) => None,
        }
    }

    /// The number as a floating point number (an integer past 2^53 is
    /// rounded).
    #[allow(
        clippy::cast_precision_loss,
        reason = "an integer past 2^53 is rounded to the nearest f64, which is what this returns"
    )]
    pub(crate) fn as_f64(self) -> f64 {
        match self {
            Self::Pos(number) => number as f64,
            Self::Neg(number) => number as f64,
            Self::Float(number) => number,
        }
    }

    fn of(number: &Number) -> Self {
        number
            .as_u64()
            .map(Self::Pos)
            .or_else(|| number.as_i64().map(Self::Neg))
            .unwrap_or_else(|| Self::Float(number.as_f64().unwrap_or(f64::NAN)))
    }
}

/// A JSON value that is not a tagged cell: its value when it is a scalar, and
/// only its kind when it is an array or an object.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RawScalar<'a> {
    Null,
    Bool(bool),
    Number(RawNumber),
    Str(&'a str),
    Array,
    Object,
}

impl<'a> RawScalar<'a> {
    pub(crate) fn of(value: &'a Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(flag) => Self::Bool(*flag),
            Value::Number(number) => Self::Number(RawNumber::of(number)),
            Value::String(text) => Self::Str(text),
            Value::Array(_) => Self::Array,
            Value::Object(_) => Self::Object,
        }
    }

    /// The text, when the value is a string.
    pub(crate) fn as_str(&self) -> Option<&'a str> {
        match self {
            Self::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The kind of the value.
    pub(crate) fn kind(&self) -> JsonKind {
        match self {
            Self::Null => JsonKind::Null,
            Self::Bool(_) => JsonKind::Bool,
            Self::Number(_) => JsonKind::Number,
            Self::Str(_) => JsonKind::String,
            Self::Array => JsonKind::Array,
            Self::Object => JsonKind::Object,
        }
    }
}

/// A cell of a row, as the JSON gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RawCell<'a> {
    /// Not an object: `null` (a cell that is not written) or a plain value.
    Plain(RawScalar<'a>),
    /// An object: a tagged cell.
    Tagged(RawTagged<'a>),
}

/// A tagged object of a cell: its `style`, and its keys other than `style`
/// (its tags), of which the first in dictionary order and whether there is
/// more than one are kept. A key that is written twice is one key whose value
/// is the last written.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawTagged<'a> {
    pub(crate) style: Option<RawScalar<'a>>,
    pub(crate) tag: Option<(&'a str, RawScalar<'a>)>,
    pub(crate) many_tags: bool,
}

impl<'a> RawCell<'a> {
    pub(crate) fn of(value: &'a Value) -> Self {
        let Value::Object(object) = value else {
            return Self::Plain(RawScalar::of(value));
        };
        let mut tagged = RawTagged {
            style: object.get("style").map(RawScalar::of),
            ..RawTagged::default()
        };
        let mut tags = object.iter().filter(|(key, _)| key.as_str() != "style");
        tagged.tag = tags
            .next()
            .map(|(key, value)| (key.as_str(), RawScalar::of(value)));
        tagged.many_tags = tags.next().is_some();
        Self::Tagged(tagged)
    }
}

/// A declared column, as the JSON gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawColumn<'a> {
    /// Whether the column is an object.
    pub(crate) object: bool,
    /// The first key, in dictionary order, that is not `type` or `style`.
    pub(crate) unknown: Option<&'a str>,
    /// The `type`.
    pub(crate) kind: Option<RawScalar<'a>>,
    /// The `style`.
    pub(crate) style: Option<RawScalar<'a>>,
}

impl<'a> RawColumn<'a> {
    pub(crate) fn of(value: &'a Value) -> Self {
        let Value::Object(object) = value else {
            return Self::default();
        };
        let unknown = object
            .keys()
            .find(|key| !["type", "style"].contains(&key.as_str()));
        Self {
            object: true,
            unknown: unknown.map(String::as_str),
            kind: object.get("type").map(RawScalar::of),
            style: object.get("style").map(RawScalar::of),
        }
    }
}

/// The `cells` of a row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RawCells<'a> {
    /// The row has no `cells`.
    Missing,
    /// `cells` is not an array.
    NotArray,
    /// `cells` is an array: its cells, up to the most a row has, and whether
    /// it holds more.
    Array {
        cells: Vec<RawCell<'a>>,
        too_many: bool,
    },
}

/// A row, as the JSON gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawRow<'a> {
    /// The first key, in dictionary order, that is not `row`, `height` or
    /// `cells`.
    pub(crate) unknown: Option<&'a str>,
    pub(crate) row: Option<RawScalar<'a>>,
    pub(crate) height: Option<RawScalar<'a>>,
    pub(crate) cells: RawCells<'a>,
}

impl<'a> RawRow<'a> {
    /// The row `value` is; `None` when it is not an object.
    pub(crate) fn of(value: &'a Value) -> Option<Self> {
        let object = value.as_object()?;
        let unknown = object
            .keys()
            .find(|key| !["row", "height", "cells"].contains(&key.as_str()));
        let cells = match object.get("cells") {
            None => RawCells::Missing,
            Some(Value::Array(array)) => RawCells::Array {
                cells: array.iter().take(MAX_CELLS).map(RawCell::of).collect(),
                too_many: array.len() > MAX_CELLS,
            },
            Some(_) => RawCells::NotArray,
        };
        Some(Self {
            unknown: unknown.map(String::as_str),
            row: object.get("row").map(RawScalar::of),
            height: object.get("height").map(RawScalar::of),
            cells,
        })
    }
}
