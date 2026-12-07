//! [`AppRewriter`]: the app part (`docProps/app.xml`) without the elements
//! that list the sheets, `HeadingPairs` and `TitlesOfParts` (ECMA-376-1:2016
//! §22.2.2), which a reader of the workbook does not need and which would
//! name sheets that are no longer there, and with its `Application` set to
//! the name of this engine (`app/application.rs`).

mod application;

use super::ns::EXTENDED;
use crate::{PartRewriter, WriteError, WriteLimits};
use application::{Child, child, prefix_of, write_element, write_name};
use std::io::{BufRead, Write};
use xlsx_graft_xml::events::{BytesEnd, Event};
use xlsx_graft_xml::{XmlLimits, XmlRewriter};

/// The elements of the root left out.
const TITLES: [&str; 2] = ["HeadingPairs", "TitlesOfParts"];

/// Writes the app part as the fields `titles` and `application` say.
pub(super) struct AppRewriter {
    /// The limits the part is read under.
    pub(super) limits: WriteLimits,
    /// Whether the sheet lists are left out.
    pub(super) titles: bool,
    /// Whether `Application` is set to the name of this engine.
    pub(super) application: bool,
}

impl PartRewriter for AppRewriter {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let (titles, application) = (self.titles, self.application);
        rewrite(original, out, &self.limits.xml, titles, application).map(drop)
    }
}

/// Reads `original` and writes it to `out`: without the children of the root
/// named in [`TITLES`], in an extended properties namespace, with everything
/// they hold, when `titles`; and, when `application`, with the content of the
/// root's `Application` child replaced by the name of this engine, and one
/// added before the root's end when there is none. Whether the part has a
/// child named in [`TITLES`].
pub(super) fn rewrite(
    original: &mut dyn BufRead,
    out: &mut dyn Write,
    limits: &XmlLimits,
    titles: bool,
    application: bool,
) -> Result<bool, WriteError> {
    let mut rewriter = XmlRewriter::new(original, out, limits);
    let mut buf = Vec::new();
    // `leaving_out` is the depth of the element whose content is not written,
    // and `end` whether its end tag is.
    let (mut depth, mut leaving_out, mut end) = (0_usize, None, false);
    let (mut found, mut named) = (false, false);
    while let Some(event) = rewriter.next(&mut buf)? {
        let before = depth;
        match &event {
            Event::Start(_) => depth = depth.saturating_add(1),
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
        if leaving_out.is_some() {
            let closes = matches!(event, Event::End(_)) && Some(before) == leaving_out;
            leaving_out = leaving_out.filter(|_| !closes);
            if closes && end {
                rewriter.write(event)?;
            }
            continue;
        }
        let kind = match &event {
            Event::Start(start) | Event::Empty(start) if before == 1 => child(&rewriter, start),
            _ => Child::Other,
        };
        found |= kind == Child::Titles;
        named |= kind == Child::Application;
        match event {
            Event::Start(_) if titles && kind == Child::Titles => {
                (leaving_out, end) = (Some(depth), false)
            }
            Event::Empty(_) if titles && kind == Child::Titles => {}
            Event::Start(start) if application && kind == Child::Application => {
                rewriter.write(Event::Start(start))?;
                write_name(&mut rewriter)?;
                (leaving_out, end) = (Some(depth), true);
            }
            Event::Empty(start) if application && kind == Child::Application => {
                let name = start.name().as_ref().to_owned();
                rewriter.write(Event::Start(start))?;
                write_name(&mut rewriter)?;
                rewriter.write(Event::End(BytesEnd::new(name)))?;
            }
            Event::Empty(root) if application && before == 0 => {
                let prefix = prefix_of(root.name().as_ref());
                let name = root.name().as_ref().to_owned();
                rewriter.write(Event::Start(root))?;
                write_element(&mut rewriter, &prefix)?;
                rewriter.write(Event::End(BytesEnd::new(name)))?;
            }
            Event::End(root) if application && before == 1 && !named => {
                write_element(&mut rewriter, &prefix_of(root.name().as_ref()))?;
                rewriter.write(Event::End(root))?;
            }
            other => rewriter.write(other)?,
        }
    }
    Ok(found)
}
