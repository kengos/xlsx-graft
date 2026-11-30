//! [`scan`]: a metadata part read to its end, for the numbers a dynamic
//! array's cell needs (`cm` of a cell, `t` and `v` of an `rc`) and, for the
//! ones the part lacks, where [`Plan`] says to add them (ECMA-376-1:2016
//! §18.9). Only the children of the root (and what a `metadataType` or a
//! `bk` holds) are read, so the memory does not depend on the size of the
//! part.
//!
//! The first of each of `metadataTypes`, the `futureMetadata` named XLDAPR and
//! `cellMetadata` is read. A cell's `bk` is matched against the `t` and `v`
//! found *before* it, so a part whose children are out of the schema's order
//! is given a `bk` of its own, not read wrongly.
//!
//! The numbers are at most [`MAX_NUMBER`] (2147483647): MS-OI29500 on
//! ECMA-376-1:2016 §18.3.1.4, note d, requires `cm` below 2147483648, and
//! MS-OI29500 on ECMA-376-1:2016 §18.9.15 sets the `t` of an `rc` at most
//! 2147483647. The `cm` is counted from 1 (MS-OI29500 on ECMA-376-1:2016
//! §18.3.1.4, note a: ECMA-376-1:2016 counts it from 0, Office reads
//! `cellMetadata` from 1; this follows Office).

mod walk;

use std::io::BufRead;
use std::num::NonZeroU32;
use walk::Walk;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader};

/// The largest `cm`, `t` and `v` (and count) the scan gives: 2147483647.
pub(super) const MAX_NUMBER: u32 = 0x7FFF_FFFF;

/// What to add to a child of the root, or where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Change {
    /// Add an item at the end of the child at this position among the
    /// children of the root, and write `count` (the new number of items) when
    /// the child has the attribute.
    Append { child: usize, count: Option<u32> },
    /// Add the whole element before the child at this position among the
    /// children of the root, or before the end of the root when it has fewer
    /// children.
    Insert { before: usize },
}

/// What [`scan`] says to write: the `t` and `v` of the `rc` and, for each of
/// `metadataTypes`, the XLDAPR `futureMetadata` and `cellMetadata`, what to
/// add (`None` when it holds what is needed).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub(super) t: u32,
    pub(super) v: u32,
    pub(super) types: Option<Change>,
    pub(super) future: Option<Change>,
    pub(super) cell: Option<Change>,
}

/// What [`scan`] found: the number `cm` takes, and what to write when the part
/// lacks something.
#[derive(Debug)]
pub(super) struct Found {
    pub(super) number: NonZeroU32,
    pub(super) plan: Option<Plan>,
}

/// One of `metadataTypes`, the XLDAPR `futureMetadata` and `cellMetadata`,
/// as the scan counted it.
#[derive(Debug)]
pub(super) struct Info {
    /// The position among the children of the root.
    pub(super) index: usize,
    /// Whether it has a `count` attribute.
    pub(super) count_attr: bool,
    /// How many items it holds.
    pub(super) children: u32,
    /// The position of the item that is wanted: from 1 for a `metadataType`
    /// of XLDAPR and for a cell's `bk` (the `cm`, counted from 1 as Office
    /// reads it, not from 0 as ECMA-376-1:2016 says: MS-OI29500 on
    /// ECMA-376-1:2016 §18.3.1.4, note a), from 0 for a future's `bk`.
    pub(super) found: Option<u32>,
}

impl Info {
    pub(super) fn at(index: usize, start: &BytesStart<'_>) -> Self {
        Self {
            index,
            count_attr: start
                .attributes()
                .flatten()
                .any(|a| a.key.as_ref() == "count"),
            children: 0,
            found: None,
        }
    }

    /// Counts an item; its position from 1. `None` past [`MAX_NUMBER`].
    pub(super) fn push(&mut self) -> Option<u32> {
        let children = self.children.checked_add(1)?;
        self.children = children;
        (children <= MAX_NUMBER).then_some(children)
    }

    /// The change that adds an item to the element, which then holds `next`.
    pub(super) fn append(&self, next: u32) -> Change {
        Change::Append {
            child: self.index,
            count: self.count_attr.then_some(next),
        }
    }
}

/// The number an element gives and what to add: the number found; else the
/// number the item added would get (`offset` more than the items held: 1 when
/// numbers start at 1) with an append; for an element that is not there, the
/// `offset` with `missing`. `None` when the items held do not leave room for
/// one more up to [`MAX_NUMBER`].
pub(super) fn number_and_change(
    info: Option<&Info>,
    offset: u32,
    missing: Change,
) -> Option<(u32, Option<Change>)> {
    match info {
        Some(Info {
            found: Some(number),
            ..
        }) => Some((*number, None)),
        Some(info) => {
            let next = info.children.checked_add(1).filter(|n| *n <= MAX_NUMBER)?;
            Some((info.children.checked_add(offset)?, Some(info.append(next))))
        }
        None => Some((offset, Some(missing))),
    }
}

/// Reads the part to its end. `Ok(None)` when it is not read: its root is not
/// `metadata` of the main namespace (Transitional or Strict, with or without
/// a prefix), or a number would pass [`MAX_NUMBER`].
///
/// # Errors
///
/// The error of the reader: the XML is not well formed, or `R` fails.
pub(super) fn scan<R: BufRead>(
    reader: &mut XmlStreamReader<R>,
) -> Result<Option<Found>, XmlStreamError> {
    let mut walk = Walk::default();
    let mut buf = Vec::new();
    loop {
        let read = match reader.read_event_into(&mut buf)? {
            Event::Eof => return Ok(walk.finish()),
            Event::Start(start) => walk.open(reader, &start, true),
            Event::Empty(start) => walk.open(reader, &start, false),
            Event::End(_) => {
                walk.close();
                Some(())
            }
            _ => Some(()),
        };
        if read.is_none() {
            return Ok(None);
        }
    }
}
