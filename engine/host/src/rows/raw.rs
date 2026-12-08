//! What a cell, a column and the keys of a row are before they are checked:
//! a value of the JSON kept as the smallest thing the checks need (a scalar's
//! value, or only the kind of an array or an object), so that a batch of rows
//! is read without a `serde_json::Value` tree. The checks are in `cell.rs`,
//! `column.rs` and `row.rs`.

use super::error::JsonKind;
use serde_json::{Number, Value};
use std::borrow::Cow;
use std::cmp::Ordering;
use xlsx_graft_write::formula::{FormulaError, MAX_FORMULA_UNITS, Prepared, prepare};

/// The most UTF-16 code units of a formula that [`prepare`] is called for:
/// twice the most Excel allows. A longer text is refused as too long without
/// `prepare` being called on it, so that reading a long formula does not take
/// memory in proportion to its length (`prepare` holds a token for each part
/// of the formula). It is twice, not once, because `prepare` adds the prefixes a
/// workbook stores (`_xlfn.`) and takes away the ones the text already
/// wrote, so a text past the most can still be a formula that is within it
/// once prepared, which `prepare` accepts. A text over this limit is refused
/// before any other fault of the formula (a leading `=`, for one) is found.
const MAX_UNITS_BEFORE_PREPARE: usize = 2 * MAX_FORMULA_UNITS;

/// [`prepare`] of `text`, except that a text of more than
/// [`MAX_UNITS_BEFORE_PREPARE`] UTF-16 code units is [`FormulaError::TooLong`]
/// without `prepare` being called on it.
fn prepare_within_limit(text: &str) -> Result<Prepared, FormulaError> {
    let units = text.encode_utf16().count();
    if units > MAX_UNITS_BEFORE_PREPARE {
        return Err(FormulaError::TooLong { units });
    }
    prepare(text)
}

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

    /// The number of an `i64`: the parser gives a negative integer as one.
    pub(crate) fn from_i64(number: i64) -> Self {
        u64::try_from(number).map_or(Self::Neg(number), Self::Pos)
    }

    fn of(number: &Number) -> Self {
        number
            .as_u64()
            .map(Self::Pos)
            .or_else(|| number.as_i64().map(Self::Neg))
            // `as_f64` returns no number only for a number `serde_json`'s
            // `arbitrary_precision` holds, which this crate does not enable; a
            // NaN would be refused by `RowsWriter::push_cell` (`NotFinite`).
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
    Str(Cow<'a, str>),
    Array,
    Object,
}

impl<'a> RawScalar<'a> {
    pub(crate) fn of(value: &'a Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(flag) => Self::Bool(*flag),
            Value::Number(number) => Self::Number(RawNumber::of(number)),
            Value::String(text) => Self::Str(Cow::Borrowed(text)),
            Value::Array(_) => Self::Array,
            Value::Object(_) => Self::Object,
        }
    }

    /// The text, when the value is a string.
    pub(crate) fn as_str(&self) -> Option<&str> {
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

/// A tagged object of a cell: its `style`, its `result` and `array` (keys of
/// a formula cell), and its keys other than those three (its tags), of which
/// the first in dictionary order and whether there is more than one are kept.
/// A key that is written twice is one key whose value is the last written.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawTagged<'a> {
    pub(crate) style: Option<RawScalar<'a>>,
    pub(crate) tag: Option<(Cow<'a, str>, RawScalar<'a>)>,
    pub(crate) many_tags: bool,
    /// The `result`.
    pub(crate) result: Option<RawScalar<'a>>,
    /// The `array`.
    pub(crate) array: Option<RawScalar<'a>>,
    /// The `formula` prepared for writing, when the cell has the key
    /// `formula` and its value is a string: the formula is checked as the
    /// key is read, so the text it makes is held here for the value to
    /// borrow.
    pub(crate) prepared: Option<Result<Prepared, FormulaError>>,
}

impl<'a> RawTagged<'a> {
    /// Adds the key `key` with the value `value`: the `style`, the `result`,
    /// the `array`, or a tag. Of the tags the first in dictionary order is
    /// kept, and `many_tags` says there was another; a key added again has
    /// the value added last.
    pub(crate) fn insert(&mut self, key: Cow<'a, str>, value: RawScalar<'a>) {
        match &*key {
            "style" => self.style = Some(value),
            "result" => self.result = Some(value),
            "array" => self.array = Some(value),
            _ => self.insert_tag(key, value),
        }
    }

    /// Adds the tag `key` with the value `value`.
    fn insert_tag(&mut self, key: Cow<'a, str>, value: RawScalar<'a>) {
        if key == "formula" {
            self.prepared = value.as_str().map(prepare_within_limit);
        }
        let Some((first, kept)) = &mut self.tag else {
            self.tag = Some((key, value));
            return;
        };
        match key.cmp(first) {
            Ordering::Equal => *kept = value,
            Ordering::Greater => self.many_tags = true,
            Ordering::Less => {
                self.many_tags = true;
                self.tag = Some((key, value));
            }
        }
    }
}

impl<'a> RawCell<'a> {
    pub(crate) fn of(value: &'a Value) -> Self {
        let Value::Object(object) = value else {
            return Self::Plain(RawScalar::of(value));
        };
        let mut tagged = RawTagged::default();
        for (key, value) in object {
            tagged.insert(Cow::Borrowed(key.as_str()), RawScalar::of(value));
        }
        Self::Tagged(tagged)
    }
}

/// A declared column, as the JSON gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawColumn<'a> {
    /// Whether the column is an object.
    pub(crate) object: bool,
    /// The first key, in dictionary order, that is not `type` or `style`.
    pub(crate) unknown: Option<Cow<'a, str>>,
    /// The `type`.
    pub(crate) kind: Option<RawScalar<'a>>,
    /// The `style`.
    pub(crate) style: Option<RawScalar<'a>>,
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
    pub(crate) unknown: Option<Cow<'a, str>>,
    pub(crate) row: Option<RawScalar<'a>>,
    pub(crate) height: Option<RawScalar<'a>>,
    pub(crate) cells: RawCells<'a>,
}

#[cfg(test)]
mod tests;
