//! [`Walk`]: the events of a metadata part, read as [`scan`](super::scan)
//! says.

use super::{Change, Found, Info, Plan, number_and_change};
use crate::metadata::{TYPE_NAME, XDA};
use crate::sheet::is_true;
use crate::structure::MAIN;
use std::io::BufRead;
use std::num::NonZeroU32;
use xlsx_graft_xml::events::BytesStart;
use xlsx_graft_xml::name::{Namespace, ResolveResult};
use xlsx_graft_xml::{XmlStreamReader, XmlVersion};

/// Which of `metadataTypes`, the XLDAPR `futureMetadata` and `cellMetadata`
/// the walk is in.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Section {
    #[default]
    Other,
    Types,
    Future,
    Cell,
}

/// The `bk` that is open.
#[derive(Default)]
enum Bk {
    #[default]
    None,
    /// A `bk` of the future metadata: whether it has the properties.
    Future { dynamic: bool },
    /// A `bk` of the cell metadata: how many children it has and the `t` and
    /// `v` of the first when it is an `rc`.
    Cell {
        children: u32,
        pair: Option<(u32, u32)>,
    },
}

#[derive(Default)]
pub(super) struct Walk {
    /// How many elements are open.
    depth: usize,
    /// How many children the root has had.
    children: usize,
    section: Section,
    bk: Bk,
    types: Option<Info>,
    future: Option<Info>,
    cell: Option<Info>,
    /// The first child that follows where a `futureMetadata` goes.
    before_future: Option<usize>,
    /// The first child that follows where a `cellMetadata` goes.
    before_cell: Option<usize>,
}

impl Walk {
    /// Reads the start tag `start` of an element at the depth `self.depth`;
    /// `None` for a root that is not read, or a number past `MAX_NUMBER`.
    pub(super) fn open<R: BufRead>(
        &mut self,
        reader: &XmlStreamReader<R>,
        start: &BytesStart<'_>,
        opened: bool,
    ) -> Option<()> {
        let (resolved, local) = reader.resolve_element(start.name());
        let namespace = if let ResolveResult::Bound(Namespace(ns)) = resolved {
            ns
        } else {
            ""
        };
        let (main, local) = (MAIN.contains(&namespace), local.as_ref());
        match self.depth {
            0 if !(main && local == "metadata") => return None,
            // The root itself (depth 0) is read by `inner`, which does
            // nothing while no `bk` is open.
            1 => self.child(start, main, local),
            2 => self.item(start, main, local, opened)?,
            _ => self.inner(start, namespace, main, local),
        }
        if opened {
            self.depth = self.depth.saturating_add(1);
        }
        Some(())
    }

    /// Reads a child of the root.
    fn child(&mut self, start: &BytesStart<'_>, main: bool, local: &str) {
        let index = self.children;
        self.children = self.children.saturating_add(1);
        self.section = Section::Other;
        if !main {
            return;
        }
        if matches!(local, "cellMetadata" | "valueMetadata" | "extLst") {
            self.before_future.get_or_insert(index);
        }
        if matches!(local, "valueMetadata" | "extLst") {
            self.before_cell.get_or_insert(index);
        }
        match local {
            "metadataTypes" if self.types.is_none() => {
                self.types = Some(Info::at(index, start));
                self.section = Section::Types;
            }
            "futureMetadata" if self.future.is_none() && is_xldapr(start) => {
                self.future = Some(Info::at(index, start));
                self.section = Section::Future;
            }
            "cellMetadata" if self.cell.is_none() => {
                self.cell = Some(Info::at(index, start));
                self.section = Section::Cell;
            }
            _ => {}
        }
    }

    /// Reads an element of `metadataTypes`, the XLDAPR `futureMetadata` or
    /// `cellMetadata`, at depth 2: a `metadataType` or a `bk`. `None` for a
    /// number past `MAX_NUMBER`.
    fn item(
        &mut self,
        start: &BytesStart<'_>,
        main: bool,
        local: &str,
        opened: bool,
    ) -> Option<()> {
        match (self.section, local) {
            (Section::Types, "metadataType") if main => {
                let xldapr = is_xldapr(start);
                let info = self.types.as_mut()?;
                let position = info.push()?;
                if xldapr {
                    info.found.get_or_insert(position);
                }
            }
            (Section::Future, "bk") if main => {
                self.future.as_mut()?.push()?;
                self.bk = Bk::Future { dynamic: false };
                if !opened {
                    self.end_bk();
                }
            }
            (Section::Cell, "bk") if main => {
                self.cell.as_mut()?.push()?;
                self.bk = Bk::Cell {
                    children: 0,
                    pair: None,
                };
                if !opened {
                    self.end_bk();
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Reads an element inside an item (depth 3 or more): the properties of
    /// a future's `bk`, or a child of a cell's `bk`.
    fn inner(&mut self, start: &BytesStart<'_>, namespace: &str, main: bool, local: &str) {
        let depth = self.depth;
        match &mut self.bk {
            Bk::Future { dynamic } if namespace == XDA && local == "dynamicArrayProperties" => {
                let set = |key: &str| {
                    let value = attribute(start, key);
                    value.is_some_and(|value| is_true(&value))
                };
                *dynamic |= set("fDynamic") && !set("fCollapsed");
            }
            Bk::Cell { children, pair } if depth == 3 => {
                *children = children.saturating_add(1);
                if *children == 1 && main && local == "rc" {
                    *pair = numbers(start);
                }
            }
            _ => {}
        }
    }

    /// Reads the end of an element.
    pub(super) fn close(&mut self) {
        // When an item opened at depth 2 ends, `self.depth` is still 3, before
        // it is decreased below.
        if self.depth == 3 {
            self.end_bk();
        }
        self.depth = self.depth.saturating_sub(1);
    }

    /// Reads the end of a `bk`: the future's, when it has the properties
    /// of a dynamic array that is not collapsed, gives `v`; the cell's, when
    /// its one `rc` has the `t` and `v` found, gives the number.
    fn end_bk(&mut self) {
        match std::mem::take(&mut self.bk) {
            Bk::Future { dynamic: true } => {
                for info in self.future.iter_mut() {
                    info.found.get_or_insert(info.children.saturating_sub(1));
                }
            }
            Bk::Cell {
                children: 1,
                pair: Some(pair),
            } => {
                let t = self.types.as_ref().and_then(|info| info.found);
                let v = self.future.as_ref().and_then(|info| info.found);
                let matched = Some(pair) == t.zip(v);
                for info in self.cell.iter_mut().filter(|_| matched) {
                    info.found.get_or_insert(info.children);
                }
            }
            _ => {}
        }
    }

    /// What the walk found, as the numbers and the changes to make.
    pub(super) fn finish(self) -> Option<Found> {
        let (t, types) = number_and_change(self.types.as_ref(), 1, Change::Insert { before: 0 })?;
        let before = self.before_future.unwrap_or(usize::MAX);
        let (v, future) = number_and_change(self.future.as_ref(), 0, Change::Insert { before })?;
        let before = self.before_cell.unwrap_or(usize::MAX);
        let (number, cell) = number_and_change(self.cell.as_ref(), 1, Change::Insert { before })?;
        // A cell's `bk` is matched only with the `t` and `v` found before it,
        // so a part that lacks the type or the future metadata lacks the cell
        // `bk` too: when `types` or `future` is a change, `cell` is one too.
        let changed = cell.is_some();
        Some(Found {
            number: NonZeroU32::new(number)?,
            plan: changed.then_some(Plan {
                t,
                v,
                types,
                future,
                cell,
            }),
        })
    }
}

/// Whether `start` has `name="XLDAPR"`.
fn is_xldapr(start: &BytesStart<'_>) -> bool {
    attribute(start, "name").as_deref() == Some(TYPE_NAME)
}

/// The `t` and `v` of the `rc` `start`, when both are numbers.
fn numbers(start: &BytesStart<'_>) -> Option<(u32, u32)> {
    let number = |key: &str| attribute(start, key)?.trim().parse::<u32>().ok();
    Some((number("t")?, number("v")?))
}

/// The value of the attribute `key` (without a prefix, as written) of
/// `start`, as the XML reader normalizes it.
fn attribute(start: &BytesStart<'_>, key: &str) -> Option<String> {
    let found = start.attributes().flatten().find(|a| a.key.as_ref() == key);
    found.map(|a| {
        let value = a.normalized_value(XmlVersion::Implicit1_0);
        value.unwrap_or_default().into_owned()
    })
}
