//! The types a diagnostic argument may have, and how an argument is written
//! into the `args` object.

use crate::{Echo, Limit};
use serde::Serialize;
use serde::ser::SerializeMap;
use std::fmt;

/// A type a [`Diagnostic`](crate::Diagnostic) field may have: what a
/// consumer can render from without parsing engine prose.
///
/// The set is closed on purpose: `u64`, `bool`, [`Echo`] (never a raw
/// `String`, so no unsanitized text reaches a diagnostic), [`Limit`] (written
/// as its bare number), [`OptionalNumber`] (a number that is left out of `args`
/// when it has none) and reason enums.
/// A reason enum is declared through `reasons!` (in `reason.rs`), which writes
/// each variant as the literal snake_case string given there for both
/// `Serialize` and `Display`, and implements this trait. A value the engine
/// coins to classify is snake_case; a value that repeats what the caller
/// wrote is an [`Echo`], spelled as the caller wrote it.
pub(crate) trait ArgValue: Serialize + fmt::Display {
    /// Whether the argument is left out of `args`: only a value that says
    /// it has nothing to write, such as an [`OptionalNumber`] of `None`.
    fn absent(&self) -> bool {
        false
    }

    /// Writes the argument `field` into `map`: under its camelCase wire key
    /// unless it is [absent](Self::absent). A value that holds several
    /// arguments overrides this to write each under its own key.
    fn write<M: SerializeMap>(&self, map: &mut M, field: &str) -> Result<(), M::Error> {
        if self.absent() {
            return Ok(());
        }
        map.serialize_entry(&wire_key(field), self)
    }
}

impl ArgValue for u64 {}
impl ArgValue for bool {}
impl ArgValue for Echo {}
impl ArgValue for Limit {}

/// A number an argument may leave out: written as its bare number when it is
/// `Some`, and not written at all (the key is not in `args`) when it is
/// `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OptionalNumber(pub Option<u64>);

impl fmt::Display for OptionalNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(number) => write!(f, "{number}"),
            None => Ok(()),
        }
    }
}

impl Serialize for OptionalNumber {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl ArgValue for OptionalNumber {
    fn absent(&self) -> bool {
        self.0.is_none()
    }
}

/// The row numbers an `op_refused` diagnostic may carry, each left out of
/// `args` when it is `None`. They are held together in one box, so that the
/// diagnostic stays small; each is written under its own key (`row`, `lastRow`,
/// `lastColumn`, `firstRow`), never under the key of the field that holds them
/// (`rows`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct RowArgs {
    /// `row`: the row the op gave (`row_out_of_order`) or writes to
    /// (`row_in_appended_rows`).
    pub row: OptionalNumber,
    /// `lastRow`: the last row written to the sheet or, for the first row of
    /// an `appendRows` op, the last row of the sheet, with the rows an
    /// earlier `appendRows` op gave.
    pub last_row: OptionalNumber,
    /// `lastColumn`: the column of the last cell written in the last row.
    pub last_column: OptionalNumber,
    /// `firstRow`: the first row the `appendRows` ops wrote to the sheet.
    pub first_row: OptionalNumber,
}

// `ArgValue` requires `Display`; no message uses it.
impl fmt::Display for RowArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {}",
            self.row, self.last_row, self.last_column, self.first_row
        )
    }
}

impl Serialize for RowArgs {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.write_each(&mut map)?;
        map.end()
    }
}

impl RowArgs {
    /// Writes each number that is not absent under its own key.
    fn write_each<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        entry(map, "row", &self.row)?;
        entry(map, "last_row", &self.last_row)?;
        entry(map, "last_column", &self.last_column)?;
        entry(map, "first_row", &self.first_row)
    }
}

impl ArgValue for Box<RowArgs> {
    fn write<M: SerializeMap>(&self, map: &mut M, _field: &str) -> Result<(), M::Error> {
        self.write_each(map)
    }
}

/// Writes the argument `field` (a Rust field name) into `map` under its
/// camelCase wire key, unless the value is [absent](ArgValue::absent); a value
/// that holds several arguments writes each under its own key.
pub(crate) fn entry<M: SerializeMap, T: ArgValue>(
    map: &mut M,
    field: &str,
    value: &T,
) -> Result<(), M::Error> {
    value.write(map, field)
}

/// The camelCase wire key of a snake_case field name: `relationship_id`
/// becomes `relationshipId`.
pub(crate) fn wire_key(field: &str) -> String {
    let mut key = String::with_capacity(field.len());
    let mut upper = false;
    for c in field.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            key.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            key.push(c);
        }
    }
    key
}

#[cfg(test)]
mod tests;
