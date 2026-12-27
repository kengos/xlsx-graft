//! [`Form`]: the forms a bound may take, one for each place a bound is read:
//! the numbers it may be, its tags, and the hint of a value that is none of
//! them.

use super::TagKind;

/// What a number of a bound may be.
#[derive(Clone, Copy)]
pub(in super::super) enum Number {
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
    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::Integer | Self::Length => "an integer",
            Self::Decimal | Self::Percent => "a number",
        }
    }
}

/// The forms a bound may take: the numbers it may be (when it may be one),
/// the tags besides `number` it may have, and the hint of a value that is
/// none of them.
pub(in super::super) struct Form {
    pub(super) number: Option<Number>,
    pub(super) tags: &'static [TagKind],
    pub(super) hint: &'static str,
}

/// The bound of a `whole` data validation.
pub(in super::super) const WHOLE: Form = Form {
    number: Some(Number::Integer),
    tags: &[TagKind::Formula],
    hint: "an integer or {\"formula\"}",
};

/// The bound of a `decimal` data validation.
pub(in super::super) const DECIMAL: Form = Form {
    number: Some(Number::Decimal),
    tags: &[TagKind::Formula],
    hint: "a number or {\"formula\"}",
};

/// The bound of a `textLength` data validation.
pub(in super::super) const TEXT_LENGTH: Form = Form {
    number: Some(Number::Length),
    tags: &[TagKind::Formula],
    hint: "an integer of 0 or more or {\"formula\"}",
};

/// The bound of a `date` data validation.
pub(in super::super) const DATE: Form = Form {
    number: None,
    tags: &[TagKind::Date, TagKind::DateTime, TagKind::Formula],
    hint: "{\"date\"}, {\"datetime\"} or {\"formula\"}",
};

/// The bound of a `time` data validation.
pub(in super::super) const TIME: Form = Form {
    number: None,
    tags: &[TagKind::Time, TagKind::Formula],
    hint: "{\"time\"} or {\"formula\"}",
};

/// The bound of a `cellIs` conditional format.
pub(in super::super) const CELL_IS: Form = Form {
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
pub(in super::super) const POINT_NUMBER: Form = DECIMAL;

/// The value of a point of the type `percent` or `percentile`.
pub(in super::super) const POINT_PERCENT: Form = Form {
    number: Some(Number::Percent),
    tags: &[TagKind::Formula],
    hint: "a number or {\"formula\"}",
};

/// The value of a point of the type `formula`.
pub(in super::super) const POINT_FORMULA: Form = Form {
    number: None,
    tags: &[TagKind::Formula],
    hint: "{\"formula\"}",
};
