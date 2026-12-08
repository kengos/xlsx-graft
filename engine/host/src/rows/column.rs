//! [`ColumnType`] and the declaration of the columns of a batch.

use super::cell::style_name;
use super::error::{JsonAt, RowsJsonError, RowsJsonReason, echo};
use super::raw::{RawColumn, RawScalar};
use super::{Lookups, MAX_CELLS, at};
use std::fmt;

/// How a column's plain JSON values are read: the value a cell holds when it
/// is not a tagged object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColumnType {
    /// A string is a string, a number a number and a boolean a boolean.
    Auto,
    /// A string only, kept as the string it is.
    String,
    /// A number only: an integer of at most 2^53 in absolute value is an
    /// integer; an integer of the `i64` or `u64` range past 2^53 is refused
    /// with [`InexactInteger`](super::RowsJsonReason::InexactInteger); any
    /// other number is a floating point number.
    Number,
    /// A boolean only.
    Bool,
    /// A string `YYYY-MM-DD`.
    Date,
    /// A string `hh:mm`, `hh:mm:ss` or `hh:mm:ss.s…`.
    Time,
    /// A string `YYYY-MM-DDThh:mm`, `YYYY-MM-DDThh:mm:ss` or
    /// `YYYY-MM-DDThh:mm:ss.s…`.
    DateTime,
    /// A string `h…:mm`, `h…:mm:ss` or `h…:mm:ss.s…`, the hours may be 24
    /// or more: an elapsed time.
    Duration,
}

impl ColumnType {
    /// The type named `name` (`auto`, `string`, `number`, `bool`, `date`,
    /// `time`, `datetime` or `duration`, in lower case); `None` for any
    /// other text.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "auto" => Self::Auto,
            "string" => Self::String,
            "number" => Self::Number,
            "bool" => Self::Bool,
            "date" => Self::Date,
            "time" => Self::Time,
            "datetime" => Self::DateTime,
            "duration" => Self::Duration,
            _ => return None,
        })
    }

    /// The name [`from_name`](Self::from_name) reads.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::String => "string",
            Self::Number => "number",
            Self::Bool => "bool",
            Self::Date => "date",
            Self::Time => "time",
            Self::DateTime => "datetime",
            Self::Duration => "duration",
        }
    }
}

impl fmt::Display for ColumnType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A declared column: how its plain values are read and the cell format its
/// cells have unless a cell has its own.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Column {
    pub(super) kind: ColumnType,
    pub(super) style: Option<u32>,
}

/// The columns `array` declares, the element `i` being column `i + 1`.
pub(super) fn decode_columns(
    array: &[RawColumn<'_>],
    lookups: &Lookups<'_>,
) -> Result<Vec<Column>, RowsJsonError> {
    if array.len() > MAX_CELLS {
        return Err(at(
            JsonAt::Column { index: MAX_CELLS },
            RowsJsonReason::TooManyCells,
        ));
    }
    array
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            decode_column(raw, lookups).map_err(|reason| at(JsonAt::Column { index }, reason))
        })
        .collect()
}

fn decode_column(raw: &RawColumn<'_>, lookups: &Lookups<'_>) -> Result<Column, RowsJsonReason> {
    if !raw.object {
        return Err(RowsJsonReason::NotObject);
    }
    if let Some(key) = &raw.unknown {
        return Err(RowsJsonReason::UnknownKey(echo(key)));
    }
    let kind = match &raw.kind {
        None => ColumnType::Auto,
        Some(RawScalar::Str(name)) => {
            ColumnType::from_name(name).ok_or_else(|| RowsJsonReason::ColumnType(echo(name)))?
        }
        Some(other) => {
            return Err(RowsJsonReason::Mismatch {
                expected: ColumnType::String,
                found: other.kind(),
            });
        }
    };
    let style = raw
        .style
        .as_ref()
        .map(|name| style_name(name, lookups))
        .transpose()?;
    Ok(Column { kind, style })
}
