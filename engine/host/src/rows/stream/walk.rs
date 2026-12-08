//! The third pass over a batch: the last `rows`, read one row at a time. Each
//! row is read into raw values, checked, and pushed before the next is read.

use super::super::Lookups;
use super::super::cell::decode as decode_cell;
use super::super::column::Column;
use super::super::error::{JsonAt, RowsJsonError, RowsJsonReason, RowsReadError};
use super::super::raw::RawRow;
use super::super::row::read_head;
use super::syntax;
use super::visit::RowVisitor;
use crate::skip::{Key, top_object};
use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::fmt;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::{Row, RowCell};

/// What is read of the rows so far, and what the rows are pushed to.
struct Walk<'w, E> {
    columns: &'w [Column],
    lookups: &'w Lookups<'w>,
    /// The number of the row pushed last, or the last row of the batch
    /// before.
    previous: u32,
    /// The position in `rows` of the next element.
    index: usize,
    push: &'w mut dyn FnMut(&Row<'_>) -> Result<(), E>,
    /// What ended the reading, kept for the caller.
    fault: Option<RowsReadError<E>>,
}

/// Reads the `count`th `rows` key of the object `json`, which is the last. The
/// key is known to be there and to hold an array.
pub(super) fn read<E>(
    json: &[u8],
    count: usize,
    columns: &[Column],
    lookups: &Lookups<'_>,
    last_row: u32,
    push: &mut dyn FnMut(&Row<'_>) -> Result<(), E>,
) -> Result<(), RowsReadError<E>> {
    let mut walk = Walk {
        columns,
        lookups,
        previous: last_row,
        index: 0,
        push,
        fault: None,
    };
    let top = Top {
        walk: &mut walk,
        target: count,
    };
    match top_object(json, top) {
        Ok(_) => Ok(()),
        // The error is the fault `Walk` kept. `syntax(error)` gives a `NotJson`
        // fault when `Walk` kept none, which does not happen: the envelope pass
        // has already found any syntax error.
        Err(error) => Err(walk
            .fault
            .take()
            .unwrap_or(RowsReadError::Json(syntax(error)))),
    }
}

impl<E> Walk<'_, E> {
    /// Checks the element `raw` of `rows`, which is the next, and pushes it.
    fn accept(&mut self, raw: Option<RawRow<'_>>) -> Result<(), RowsReadError<E>> {
        let index = self.index;
        self.index += 1;
        let head = read_head(raw.as_ref(), index, self.previous).map_err(RowsReadError::Json)?;
        let mut cells = Vec::with_capacity(head.cells.len());
        // `read_head` checks that a row has at most 16,384 cells, so the
        // columns `1_u16..` that are zipped with them never overflow.
        for ((cell_index, cell), column) in head.cells.iter().enumerate().zip(1_u16..) {
            // `read_head` checks the row number, and the column is at most
            // 16,384, so the cell is on the sheet and the error is not
            // returned.
            let off_sheet = RowsJsonError {
                at: JsonAt::Row { index },
                reason: RowsJsonReason::RowNumber,
            };
            let at = CellRef::new(column, head.number).ok_or(RowsReadError::Json(off_sheet))?;
            let found = decode_cell(cell, self.columns.get(cell_index), at, self.lookups).map_err(
                |fault| {
                    let at = JsonAt::Cell {
                        row_index: index,
                        cell_index,
                        row: head.number,
                        form: fault.form,
                    };
                    RowsReadError::Json(RowsJsonError {
                        at,
                        reason: fault.reason,
                    })
                },
            )?;
            if let Some((style, value)) = found {
                cells.push(RowCell::new(column, style, value));
            }
        }
        let mut row = Row::new(head.number, &cells);
        row.height = head.height;
        let row_given = raw.as_ref().is_some_and(|raw| raw.row.is_some());
        (self.push)(&row).map_err(|error| RowsReadError::Push {
            index,
            row_given,
            error,
        })?;
        self.previous = head.number;
        Ok(())
    }
}

/// The object: reads the `target`th `rows` key and drops the other keys.
struct Top<'w, 'p, E> {
    walk: &'w mut Walk<'p, E>,
    target: usize,
}

impl<'de, E> Visitor<'de> for Top<'_, '_, E> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a batch of rows")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut seen = 0;
        while let Some(Key(key)) = map.next_key()? {
            seen += usize::from(key == "rows");
            if key == "rows" && seen == self.target {
                map.next_value_seed(RowsArray {
                    walk: &mut *self.walk,
                })?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(())
    }
}

/// The array `rows`.
struct RowsArray<'w, 'p, E> {
    walk: &'w mut Walk<'p, E>,
}

impl<'de, E> DeserializeSeed<'de> for RowsArray<'_, '_, E> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, E> Visitor<'de> for RowsArray<'_, '_, E> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an array of rows")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq
            .next_element_seed(RowElement {
                walk: &mut *self.walk,
            })?
            .is_some()
        {}
        Ok(())
    }
}

/// An element of `rows`: read, checked and pushed. A fault ends the reading
/// with an error of the parser's type, and the fault itself is kept in the
/// `Walk`.
struct RowElement<'w, 'p, E> {
    walk: &'w mut Walk<'p, E>,
}

impl<'de, E> DeserializeSeed<'de> for RowElement<'_, '_, E> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        let raw = deserializer.deserialize_any(RowVisitor)?;
        self.walk.accept(raw).map_err(|fault| {
            self.walk.fault = Some(fault);
            de::Error::custom("the batch is refused")
        })
    }
}

#[cfg(test)]
mod tests;
