//! [`WorkbookRewriter`]: the workbook part written again with the sheets,
//! the defined names, the workbook views and `calcPr` the edit changed,
//! and every other byte as it was.
//!
//! [`Plan`] (`rewrite/plan.rs`) is what the state says to write. The part is
//! read with an `XmlRewriter` and each event written as it came, except in
//! the places the plan changes, which are the children of the root in its
//! own namespace (the places the model reads, `structure/model/walk.rs`).
//! The walk is in `rewrite/run.rs`, and the places are:
//!
//! - **`rewrite/sheets.rs`**: `sheets` is read to its end, and its `sheet`
//!   elements written again in the order the plan gives, with the new ones.
//! - **`rewrite/names.rs`**: each `definedName` is dropped, written again
//!   or written as it was, and the names added are written last.
//! - **`rewrite/insert.rs`**: the workbook views, `calcPr`, and the
//!   `definedNames` and `calcPr` elements the part did not have.
//! - **`rewrite/views.rs`**: the `workbookView` a workbook that has none is
//!   given, in its `bookViews` or in a new one.
//!
//! Names, attribute values and text are written through
//! [`escape`](xlsx_graft_cell::escape) first when they are values, and then
//! through `xml_attribute` or `xml_text`; the plan holds each in the first
//! form.

mod insert;
mod names;
mod plan;
mod run;
mod sheets;
mod views;

pub(super) use insert::text_of;
pub(crate) use insert::with_attributes;

use crate::{PartRewriter, WriteError, WriteLimits};
use names::NameOut;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use views::ViewOut;

/// A sheet to write, in its place in the list.
pub(super) enum SheetOut {
    /// A sheet of the workbook that was opened: the position of its
    /// element among the original `sheet`s, its new name when renamed, and
    /// its new `state` when that changed (`Some(None)` removes it).
    Original {
        index: usize,
        name: Option<String>,
        state: Option<Option<&'static str>>,
    },
    /// A sheet added, with its `state` attribute when it is not visible.
    Added {
        name: String,
        sheet_id: u32,
        rid: String,
        state: Option<&'static str>,
    },
}

/// What to write of the workbook part.
pub(super) struct Plan {
    /// The sheets in their order, when they changed.
    sheets: Option<Vec<SheetOut>>,
    /// Whether the sheets or their names or order changed (not a state).
    titles: bool,
    /// Whether a defined name was removed, written again or added.
    names_changed: bool,
    /// How many defined names are written.
    names_total: usize,
    /// The original defined names left out, by position among them.
    removed: BTreeSet<usize>,
    /// The original defined names written again, by position among them.
    rebuilt: BTreeMap<usize, NameOut>,
    /// The defined names added, in order.
    added: Vec<NameOut>,
    /// The workbook views, by position among them.
    views: Vec<ViewOut>,
    /// Whether a view gets an attribute written.
    views_changed: bool,
    /// The `workbookView` to add when the part has none, `None` when it
    /// is not to be written (the first sheet is the active one).
    insert_views: Option<ViewOut>,
    /// Whether a `bookViews` is written to hold `insert_views`, the part
    /// having none (else the view goes in the one it has, wherever it is).
    views_block: bool,
    /// Whether `calcPr` gets `fullCalcOnLoad`.
    full_calc: bool,
    /// Whether the part has no `calcPr` to give it to.
    insert_calc: bool,
    /// Whether names are added and the part has no `definedNames` element to
    /// write them in.
    insert_names: bool,
}

/// Writes the workbook part as a [`Plan`] says.
pub(super) struct WorkbookRewriter {
    pub(super) plan: Plan,
    pub(super) limits: WriteLimits,
}

impl PartRewriter for WorkbookRewriter {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        run::run(&self.plan, original, out, &self.limits.xml)
    }
}
