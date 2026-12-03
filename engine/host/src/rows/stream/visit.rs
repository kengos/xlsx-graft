//! The visitors that read the JSON of a cell, a column and a row into the raw
//! values of `raw.rs`, each in one pass over the bytes and with no
//! `serde_json::Value`: a value that is not needed is read and dropped, a
//! string is borrowed from the bytes unless it has an escape, and of the keys
//! a row, a column or a tagged cell does not take only the first in
//! dictionary order is kept.

use super::super::raw::{RawCell, RawCells, RawColumn, RawNumber, RawRow, RawScalar, RawTagged};
use crate::rows::MAX_CELLS;
use crate::skip::Key;
use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;

/// Implements the `Visitor` methods of a boolean, a number, a string and
/// `null` as the `RawScalar` each is, turned into the visitor's value by
/// `$wrap`.
macro_rules! atoms {
    ($wrap:expr) => {
        fn visit_bool<E: de::Error>(self, flag: bool) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Bool(flag)))
        }

        fn visit_i64<E: de::Error>(self, number: i64) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Number(RawNumber::from_i64(number))))
        }

        fn visit_u64<E: de::Error>(self, number: u64) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Number(RawNumber::Pos(number))))
        }

        fn visit_f64<E: de::Error>(self, number: f64) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Number(RawNumber::Float(number))))
        }

        fn visit_borrowed_str<E: de::Error>(self, text: &'de str) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Str(Cow::Borrowed(text))))
        }

        fn visit_str<E: de::Error>(self, text: &str) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Str(Cow::Owned(text.to_owned()))))
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(($wrap)(RawScalar::Null))
        }
    };
}

/// The value of a visitor for a value that is not what it reads (a row that is
/// not an object, a column that is not an object): the default of its type.
fn other<T: Default>(_: RawScalar<'_>) -> T {
    T::default()
}

/// `cells` that is not an array.
fn not_array<'a>(_: RawScalar<'_>) -> RawCells<'a> {
    RawCells::NotArray
}

/// Reads an array to its end and drops its elements.
fn drain_seq<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<(), A::Error> {
    while seq.next_element::<IgnoredAny>()?.is_some() {}
    Ok(())
}

/// Reads an object to its end and drops its keys and values.
fn drain_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<(), A::Error> {
    while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
    Ok(())
}

/// Keeps in `first` the least, in dictionary order, of the key it holds and
/// `key`.
pub(super) fn keep_first<'de>(first: &mut Option<Cow<'de, str>>, key: Cow<'de, str>) {
    *first = first.take().into_iter().chain(Some(key)).min();
}

impl<'de> Deserialize<'de> for RawScalar<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ScalarVisitor)
    }
}

struct ScalarVisitor;

impl<'de> Visitor<'de> for ScalarVisitor {
    type Value = RawScalar<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    atoms!(std::convert::identity);

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        drain_seq(seq)?;
        Ok(RawScalar::Array)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        drain_map(map)?;
        Ok(RawScalar::Object)
    }
}

impl<'de> Deserialize<'de> for RawCell<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(CellVisitor)
    }
}

struct CellVisitor;

impl<'de> Visitor<'de> for CellVisitor {
    type Value = RawCell<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a cell")
    }

    atoms!(RawCell::Plain);

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        drain_seq(seq)?;
        Ok(RawCell::Plain(RawScalar::Array))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut tagged = RawTagged::default();
        while let Some(Key(key)) = map.next_key()? {
            let value: RawScalar<'de> = map.next_value()?;
            if key == "style" {
                tagged.style = Some(value);
                continue;
            }
            let Some((first, kept)) = &mut tagged.tag else {
                tagged.tag = Some((key, value));
                continue;
            };
            match key.cmp(first) {
                Ordering::Equal => *kept = value,
                Ordering::Greater => tagged.many_tags = true,
                Ordering::Less => {
                    tagged.many_tags = true;
                    tagged.tag = Some((key, value));
                }
            }
        }
        Ok(RawCell::Tagged(tagged))
    }
}

impl<'de> Deserialize<'de> for RawCells<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(CellsVisitor)
    }
}

struct CellsVisitor;

impl<'de> Visitor<'de> for CellsVisitor {
    type Value = RawCells<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the cells of a row")
    }

    atoms!(not_array);

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut cells = Vec::new();
        let mut too_many = false;
        while let Some(cell) = seq.next_element::<RawCell<'de>>()? {
            too_many |= cells.len() >= MAX_CELLS;
            if !too_many {
                cells.push(cell);
            }
        }
        Ok(RawCells::Array { cells, too_many })
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        drain_map(map)?;
        Ok(RawCells::NotArray)
    }
}

impl<'de> Deserialize<'de> for RawColumn<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ColumnVisitor)
    }
}

struct ColumnVisitor;

impl<'de> Visitor<'de> for ColumnVisitor {
    type Value = RawColumn<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a column")
    }

    atoms!(other);

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        drain_seq(seq)?;
        Ok(RawColumn::default())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut column = RawColumn {
            object: true,
            ..RawColumn::default()
        };
        while let Some(Key(key)) = map.next_key()? {
            match &*key {
                "type" => column.kind = Some(map.next_value()?),
                "style" => column.style = Some(map.next_value()?),
                _ => {
                    keep_first(&mut column.unknown, key);
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(column)
    }
}

/// Reads an element of `rows`: `None` when it is not an object.
pub(super) struct RowVisitor;

impl<'de> Visitor<'de> for RowVisitor {
    type Value = Option<RawRow<'de>>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a row")
    }

    atoms!(other);

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        drain_seq(seq)?;
        Ok(None)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut row = RawRow {
            unknown: None,
            row: None,
            height: None,
            cells: RawCells::Missing,
        };
        while let Some(Key(key)) = map.next_key()? {
            match &*key {
                "row" => row.row = Some(map.next_value()?),
                "height" => row.height = Some(map.next_value()?),
                "cells" => row.cells = map.next_value()?,
                _ => {
                    keep_first(&mut row.unknown, key);
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(Some(row))
    }
}

#[cfg(test)]
mod tests;
