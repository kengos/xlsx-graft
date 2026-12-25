//! The elements inside one the walk skips: only how deep they go is
//! followed, and of `mergeCells` the `ref` of each `mergeCell`.

use super::Walk;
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
        self.skipped = self.skipped.saturating_add(u64::from(opened));
    }

    /// Reads the end of a skipped element, or of one inside it.
    pub(super) fn end_skipped(&mut self) {
        self.skipped = self.skipped.saturating_sub(1);
        self.extent.in_merges &= self.skipped > 0;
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
