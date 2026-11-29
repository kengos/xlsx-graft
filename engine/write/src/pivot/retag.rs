//! [`Retag`]: the pivot cache definition written again with
//! `refreshOnLoad="1"` on its root element, and every other event as it came.

use crate::structure::with_attributes;
use crate::{PartRewriter, WriteError, WriteLimits};
use std::io::{BufRead, Write};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::Event;

/// Writes a pivot cache definition with `refreshOnLoad="1"` on its root.
///
/// Only the start tag of the root (or its empty tag) is written again: the
/// attribute `refreshOnLoad` is given the value `1` in its place when the
/// root has it, and is added after the root's other attributes when it does
/// not. `Retag` does not look at `worksheetSource`, so `Retag` gives the same
/// part when its input is the output of `StructureEdit::apply`.
pub(super) struct Retag {
    /// The limits the part is read under.
    pub(super) limits: WriteLimits,
}

impl PartRewriter for Retag {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rewriter = XmlRewriter::new(original, out, &self.limits.xml);
        let mut buf = Vec::new();
        let mut at_root = true;
        while let Some(event) = rewriter.next(&mut buf)? {
            let is_root = at_root && matches!(event, Event::Start(_) | Event::Empty(_));
            at_root &= !is_root;
            let event = match event {
                Event::Start(start) if is_root => Event::Start(refreshed(&start)),
                Event::Empty(start) if is_root => Event::Empty(refreshed(&start)),
                other => other,
            };
            rewriter.write(event)?;
        }
        Ok(())
    }
}

/// `start` with `refreshOnLoad="1"`.
fn refreshed(
    start: &xlsx_graft_xml::events::BytesStart<'_>,
) -> xlsx_graft_xml::events::BytesStart<'static> {
    with_attributes(start, &[("refreshOnLoad", Some("1"))])
}
