//! The `Application` element of the app part (ECMA-376-1:2016 §22.2.2.1):
//! which element it is, and writing it.

use super::{EXTENDED, TITLES};
use crate::WriteError;
use crate::structure::edit::recalc::APPLICATION_NAME;
use std::io::{BufRead, Write};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use xlsx_graft_xml::name::{Namespace, ResolveResult};

/// Which child of the root an element is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Child {
    /// `HeadingPairs` or `TitlesOfParts`.
    Titles,
    /// `Application`.
    Application,
    /// Any other element.
    Other,
}

/// Which child of the root `start` is: an element of an extended properties
/// namespace named as [`Child`] says.
pub(super) fn child<R: BufRead, W: Write>(
    rewriter: &XmlRewriter<R, W>,
    start: &BytesStart<'_>,
) -> Child {
    let (namespace, local) = rewriter.resolve_element(start.name());
    let ours = EXTENDED
        .iter()
        .any(|ns| matches!(namespace, ResolveResult::Bound(Namespace(bound)) if bound == *ns));
    match local.as_ref() {
        "Application" if ours => Child::Application,
        name if ours && TITLES.contains(&name) => Child::Titles,
        _ => Child::Other,
    }
}

/// The prefix of the element `name` and `:`, or `""` when it has none.
pub(super) fn prefix_of(name: &str) -> String {
    name.split_once(':')
        .map_or_else(String::new, |(prefix, _)| format!("{prefix}:"))
}

/// Writes the text of the application name.
pub(super) fn write_name<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
) -> Result<(), WriteError> {
    rewriter.write(Event::Text(BytesText::new(APPLICATION_NAME)))?;
    Ok(())
}

/// Writes `<name>xlsx-graft</name>`, `name` being the element `Application`
/// written with the prefix `prefix`.
pub(super) fn write_element<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
    prefix: &str,
) -> Result<(), WriteError> {
    let name = format!("{prefix}Application");
    rewriter.write(Event::Start(BytesStart::new(name.clone())))?;
    write_name(rewriter)?;
    rewriter.write(Event::End(BytesEnd::new(name)))?;
    Ok(())
}
