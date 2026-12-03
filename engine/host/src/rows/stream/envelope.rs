//! The first pass over a batch: what its keys say, without reading their
//! values.

use super::super::error::{JsonAt, JsonKind, RowsJsonError, RowsJsonReason};
use super::syntax;
use super::visit::keep_first;
use crate::skip::{Key, Skip, top_object};
use serde::de::{MapAccess, Visitor};
use std::borrow::Cow;
use std::fmt;

/// A key that holds a value: how many times the object writes it and whether
/// the last value written is an array.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Seen {
    pub(super) count: usize,
    pub(super) array: bool,
}

/// What the keys of the batch say.
pub(super) struct Envelope<'de> {
    /// The first key, in dictionary order, that the batch does not take.
    pub(super) unknown: Option<Cow<'de, str>>,
    pub(super) columns: Seen,
    pub(super) rows: Seen,
}

/// Reads the object `json`, which takes the keys `columns`, `rows` and
/// `extra`.
pub(super) fn scan<'de>(json: &'de [u8], extra: &[&str]) -> Result<Envelope<'de>, RowsJsonError> {
    let found = top_object(json, Scan { extra }).map_err(syntax)?;
    found.ok_or(RowsJsonError {
        at: JsonAt::Root,
        reason: RowsJsonReason::NotObject,
    })
}

struct Scan<'e> {
    extra: &'e [&'e str],
}

impl<'de> Visitor<'de> for Scan<'_> {
    type Value = Envelope<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a batch of rows")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut envelope = Envelope {
            unknown: None,
            columns: Seen::default(),
            rows: Seen::default(),
        };
        while let Some(Key(key)) = map.next_key()? {
            let kind = map.next_value_seed(Skip::counting(&mut 0))?;
            let seen = |before: Seen| Seen {
                count: before.count + 1,
                array: kind == JsonKind::Array,
            };
            match &*key {
                "columns" => envelope.columns = seen(envelope.columns),
                "rows" => envelope.rows = seen(envelope.rows),
                name if self.extra.contains(&name) => {}
                _ => keep_first(&mut envelope.unknown, key),
            }
        }
        Ok(envelope)
    }
}

#[cfg(test)]
mod tests;
