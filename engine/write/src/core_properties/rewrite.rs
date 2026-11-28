//! [`ModifiedRewriter`]: the core properties part with each `dcterms:modified`
//! replaced by an element of the new date and everything else as it was read.

use super::{TERMS, XSI};
use crate::{PartRewriter, WriteError, WriteLimits};
use std::io::{BufRead, Write};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::Event;
use xlsx_graft_xml::name::{Namespace, ResolveResult};

/// Writes a core properties part with each `dcterms:modified` child of its
/// root replaced by an element of the date `modified`.
pub(super) struct ModifiedRewriter {
    /// The text of the date: `2026-11-28T12:34:56Z`.
    pub(super) modified: String,
    /// The limits the part is read under.
    pub(super) limits: WriteLimits,
}

impl PartRewriter for ModifiedRewriter {
    /// Writes each event as read, except that each `dcterms:modified` child of
    /// the root (its start tag, content and end tag, or its empty element) is
    /// not written and the element
    /// `<dcterms:modified xmlns:dcterms=… xmlns:xsi=… xsi:type="dcterms:W3CDTF">date</dcterms:modified>`
    /// is written in its place: the attributes of the element read, such as
    /// `xml:lang`, are not kept (ECMA-376-2:2021 §8.3.4.3). When the root has
    /// no such child, that element is written before the end of the root. A
    /// root with no content (`<cp:coreProperties/>`) is written as a start
    /// tag, that element and an end tag.
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rewriter = XmlRewriter::new(original, out, &self.limits.xml);
        let mut buf = Vec::new();
        let new = format!(
            "<dcterms:modified xmlns:dcterms=\"{TERMS}\" xmlns:xsi=\"{XSI}\" xsi:type=\"dcterms:W3CDTF\">{}</dcterms:modified>",
            self.modified
        );
        // `depth` is the number of elements open. `skipping` is the depth of
        // the `modified` whose content is not written, until its end tag.
        // `found` is whether the root has a `modified` child.
        let (mut depth, mut skipping, mut found) = (0_usize, None, false);
        while let Some(event) = rewriter.next(&mut buf)? {
            let before = depth;
            match &event {
                Event::Start(_) => depth = depth.saturating_add(1),
                Event::End(_) => depth = depth.saturating_sub(1),
                _ => {}
            }
            if skipping.is_some() {
                if matches!(event, Event::End(_)) && skipping == Some(before) {
                    skipping = None;
                }
                continue;
            }
            let modified = match &event {
                Event::Start(start) | Event::Empty(start) if before == 1 => {
                    let (namespace, local) = rewriter.resolve_element(start.name());
                    let terms = matches!(namespace, ResolveResult::Bound(Namespace(bound)) if bound == TERMS);
                    terms && local.as_ref() == "modified"
                }
                _ => false,
            };
            found |= modified;
            match event {
                Event::Start(_) if modified => {
                    rewriter.output_mut().write_all(new.as_bytes())?;
                    skipping = Some(depth);
                }
                Event::Empty(_) if modified => rewriter.output_mut().write_all(new.as_bytes())?,
                Event::Empty(start) if before == 0 => {
                    rewriter.write(Event::Start(start.clone()))?;
                    rewriter.output_mut().write_all(new.as_bytes())?;
                    rewriter.write(Event::End(start.to_end()))?;
                }
                Event::End(end) if before == 1 && !found => {
                    rewriter.output_mut().write_all(new.as_bytes())?;
                    rewriter.write(Event::End(end))?;
                }
                event => rewriter.write(event)?,
            }
        }
        Ok(())
    }
}
