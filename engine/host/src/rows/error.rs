//! [`RowsJsonError`]: where in a batch of rows' JSON a fault is and what it
//! is.

use serde_json::Value;
use std::fmt;
use thiserror::Error;
use xlsx_graft_cell::ValueError;

use super::column::ColumnType;

/// The longest name taken from the input that an error carries, in bytes: a
/// name that is longer is cut at a character boundary, so an error holds no
/// more than 64 bytes of a name.
const MAX_ECHO: usize = 64;

/// A fault of a batch of rows' JSON: where it is and what it is. Displayed
/// as `rows[3].cells[2]: expected number, found string`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{at}: {reason}")]
pub struct RowsJsonError {
    /// Where the fault is.
    pub at: JsonAt,
    /// What the fault is.
    pub reason: RowsJsonReason,
}

/// Where in a batch of rows' JSON a fault is. Indexes count from 0, as the
/// JSON arrays do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum JsonAt {
    /// The object holding `columns` and `rows`.
    Root,
    /// The element `index` of `columns`; the column is `index + 1`.
    Column {
        /// The position in `columns`.
        index: usize,
    },
    /// The element `index` of `rows`.
    Row {
        /// The position in `rows`.
        index: usize,
    },
    /// The element `cell_index` of the `cells` of the element `row_index` of
    /// `rows`; the cell's column is `cell_index + 1`.
    Cell {
        /// The position of the row in `rows`.
        row_index: usize,
        /// The position of the cell in the row's `cells`.
        cell_index: usize,
        /// The row's number (its `row`).
        row: u32,
    },
}

impl fmt::Display for JsonAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root => f.write_str("the batch"),
            Self::Column { index } => write!(f, "columns[{index}]"),
            Self::Row { index } => write!(f, "rows[{index}]"),
            Self::Cell {
                row_index,
                cell_index,
                ..
            } => write!(f, "rows[{row_index}].cells[{cell_index}]"),
        }
    }
}

/// What is wrong at a [`JsonAt`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RowsJsonReason {
    /// The batch, a row or a column is not a JSON object.
    #[error("not a JSON object")]
    NotObject,
    /// An object lacks a key it needs: `rows` of the batch, `cells` of a
    /// row.
    #[error("the key `{0}` is missing")]
    MissingKey(&'static str),
    /// An object has a key it does not allow (cut to 64 bytes).
    #[error("the key {0:?} is not allowed here")]
    UnknownKey(String),
    /// `columns`, `rows` or `cells` is not a JSON array.
    #[error("not a JSON array")]
    NotArray,
    /// A row's `row` is not an integer from 1 to 1,048,576, or a row that
    /// leaves out `row` is after row 1,048,576 (the row before it is row
    /// 1,048,576).
    #[error("the row number is not an integer from 1 to 1048576")]
    RowNumber,
    /// A row's `height` is not a number from 0 to 409.
    #[error("the row height is not a number from 0 to 409")]
    RowHeight,
    /// A column's `type` is not the name of a [`ColumnType`] (cut to 64
    /// bytes).
    #[error("{0:?} is not a column type")]
    ColumnType(String),
    /// A `style` is a name the caller did not declare (cut to 64 bytes).
    #[error("the style {0:?} is not declared")]
    StyleName(String),
    /// A tagged cell has more than one tag.
    #[error("a cell has more than one tag")]
    TagCount,
    /// A JSON value is not of the kind the column type or the tag takes.
    #[error("expected {expected}, found {found}")]
    Mismatch {
        /// The column type, or the tag's type, that was expected. A `type`,
        /// a `style` or an `error` expects a string, written as
        /// [`ColumnType::String`].
        expected: ColumnType,
        /// The kind of the JSON value found.
        found: JsonKind,
    },
    /// A string is not the date, time, date-time, elapsed time or error
    /// value it stands for.
    #[error("the text is not the value it stands for: {0}")]
    Value(#[from] ValueError),
    /// An integer whose absolute value is past 2^53 (and that fits an `i64`
    /// or a `u64`): a cell's number is an `f64`, which cannot hold every
    /// integer past 2^53, so the integer would be rounded without a word.
    #[error("the integer's absolute value is past 2^53")]
    InexactInteger,
    /// A row's `cells` or the `columns` has more than 16,384 elements.
    #[error("more than 16384 elements")]
    TooManyCells,
}

/// The kind of a JSON value, as [`RowsJsonReason::Mismatch`] names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum JsonKind {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool,
    /// A number.
    Number,
    /// A string.
    String,
    /// An array.
    Array,
    /// An object.
    Object,
}

impl JsonKind {
    /// The kind of `value`.
    #[must_use]
    pub fn of(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(_) => Self::Bool,
            Value::Number(_) => Self::Number,
            Value::String(_) => Self::String,
            Value::Array(_) => Self::Array,
            Value::Object(_) => Self::Object,
        }
    }
}

impl fmt::Display for JsonKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Null => "null",
            Self::Bool => "boolean",
            Self::Number => "number",
            Self::String => "string",
            Self::Array => "array",
            Self::Object => "object",
        })
    }
}

/// `text` cut to at most 64 bytes, at a character boundary.
pub(super) fn echo(text: &str) -> String {
    let end = (0..=MAX_ECHO.min(text.len()))
        .rev()
        .find(|&at| text.is_char_boundary(at))
        .unwrap_or(0);
    text.get(..end).unwrap_or_default().to_owned()
}
