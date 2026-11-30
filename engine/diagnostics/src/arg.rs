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
}

impl ArgValue for u64 {}
impl ArgValue for bool {}
impl ArgValue for Echo {}
impl ArgValue for Limit {}

/// A number an argument may leave out: written as its bare number when it is
/// `Some`, and not written at all (the key is not in `args`) when it is
/// `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// Writes the argument `field` (a Rust field name) into `map` under its
/// camelCase wire key, unless the value is [absent](ArgValue::absent).
pub(crate) fn entry<M: SerializeMap, T: ArgValue>(
    map: &mut M,
    field: &str,
    value: &T,
) -> Result<(), M::Error> {
    if value.absent() {
        return Ok(());
    }
    map.serialize_entry(&wire_key(field), value)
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
