//! What is inside an element the walk skips: only how deep its elements go
//! is followed, except in `mergeCells` and `f`. Of `mergeCells`, the `ref`
//! of each `mergeCell` is read; of an `f`, when formulas are asked for, its
//! text and whether an element is in it.

use super::Walk;
use crate::Row;
use crate::schema::{NAMESPACES, namespace};
use std::io::BufRead;
use xlsx_graft_xml::XmlStreamReader;
use xlsx_graft_xml::events::BytesStart;

impl Walk {
    /// Reads an element that starts inside a skipped one: a start tag when
    /// `opened`, else an empty element.
    pub(super) fn start_skipped<B: BufRead>(
        &mut self,
        reader: &XmlStreamReader<B>,
        start: &BytesStart<'_>,
        opened: bool,
    ) {
        // A `mergeCell` right inside `mergeCells`.
        if self.extent.in_merges && self.skipped == 1 && self.is_merge_cell(reader, start) {
            self.extent.merge(start);
        }
        if self.skipped == 1 {
            let ignorable = &self.ignorable;
            self.formulas.element(|| {
                let (resolved, _) = reader.resolve_element(start.name());
                namespace(&resolved).is_some_and(|ns| ignorable.contains(ns))
            });
        }
        self.skipped = self.skipped.saturating_add(u64::from(opened));
    }

    /// Reads the end of a skipped element, or of one inside it.
    pub(super) fn end_skipped(&mut self, row: &mut Row) {
        self.skipped = self.skipped.saturating_sub(1);
        self.extent.in_merges &= self.skipped > 0;
        if self.skipped == 0 {
            self.formulas.end(row);
        }
    }

    /// Reads text inside a skipped element.
    pub(super) fn text_skipped(&mut self, text: &str) {
        // Not the text of an element inside it.
        if self.skipped == 1 {
            self.formulas.text(text);
        }
    }

    /// Whether `start` is a `mergeCell` in the sheet's own namespace.
    fn is_merge_cell<B: BufRead>(
        &self,
        reader: &XmlStreamReader<B>,
        start: &BytesStart<'_>,
    ) -> bool {
        let (resolved, local) = reader.resolve_element(start.name());
        let ours = (self.flavor)
            .and_then(|flavor| NAMESPACES.get(flavor))
            .copied();
        namespace(&resolved) == ours && local.as_ref() == "mergeCell"
    }
}
