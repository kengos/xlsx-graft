//! The second pass over a batch: the last `columns`, read into raw columns
//! and checked.

use super::super::Lookups;
use super::super::column::{Column, decode_columns};
use super::super::error::RowsJsonError;
use super::super::raw::RawColumn;
use super::syntax;
use crate::rows::MAX_CELLS;
use crate::skip::{Key, top_object};
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::fmt;

/// The columns the `count`th `columns` key of the object `json` declares,
/// which is the last. The key is known to be there and to hold an array.
pub(super) fn read(
    json: &[u8],
    count: usize,
    lookups: &Lookups<'_>,
) -> Result<Vec<Column>, RowsJsonError> {
    let found = top_object(json, Top { target: count }).map_err(syntax)?;
    decode_columns(&found.unwrap_or_default(), lookups)
}

struct Top {
    target: usize,
}

impl<'de> Visitor<'de> for Top {
    type Value = Vec<RawColumn<'de>>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a batch of rows")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut columns = Vec::new();
        let mut seen = 0;
        while let Some(Key(key)) = map.next_key()? {
            seen += usize::from(key == "columns");
            if key == "columns" && seen == self.target {
                columns = map.next_value::<List<'de>>()?.0;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(columns)
    }
}

/// The elements of `columns`, as many as the most there may be and one more:
/// `decode_columns` refuses more than the most.
struct List<'de>(Vec<RawColumn<'de>>);

impl<'de> Deserialize<'de> for List<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(ListVisitor)
    }
}

struct ListVisitor;

impl<'de> Visitor<'de> for ListVisitor {
    type Value = List<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an array of columns")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut list = Vec::new();
        while let Some(column) = seq.next_element::<RawColumn<'de>>()? {
            if list.len() <= MAX_CELLS {
                list.push(column);
            }
        }
        Ok(List(list))
    }
}

#[cfg(test)]
mod tests;
