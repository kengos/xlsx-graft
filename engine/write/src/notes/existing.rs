//! What the two parts of the notes of a sheet hold, read as streams: for the one
//! of the texts, the cells that have a note and those whose note is the text of
//! a comment with replies; for the one of the frames, the numbers its shapes
//! have. No text of a part is kept.

mod author;

use crate::notes::MAX_ADDED;
use crate::scanned::PartReader;
use crate::sheet::{CellRange, Reach, Resolved, WrappedChildren, attribute, is_main};
use author::Author;
use std::collections::BTreeSet;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::name::{Namespace, ResolveResult};
use xlsx_graft_xml::{XmlStreamError, XmlVersion};

/// The namespace of `o:` names.
pub(super) const OFFICE: &str = "urn:schemas-microsoft-com:office:office";
/// The namespace of `v:` names.
pub(super) const VML: &str = "urn:schemas-microsoft-com:vml";

/// The `id` of the `v:shapetype` of a note.
pub(super) const SHAPE_TYPE: &str = "_x0000_t202";
/// What the `id` of a shape has before its number.
pub(super) const SHAPE: &str = "_x0000_s";

/// The number the shapes of a part without any come after.
pub(super) const FIRST_BASE: u32 = 1_024;

/// The children of a `comments` that hold its notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Child {
    Authors,
    CommentList,
}

/// Those a `comments` has, in order.
const KINDS: [Child; 2] = [Child::Authors, Child::CommentList];

/// What the part of the texts holds.
#[derive(Debug, Default)]
pub(crate) struct Comments {
    /// The cells that have a note.
    pub(super) noted: BTreeSet<CellRef>,
    /// Those of them whose note is the text of a comment with replies.
    pub(super) threaded: BTreeSet<CellRef>,
    /// How many `author`s the part has.
    pub(super) authors: u32,
}

/// What the part of the frames holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Drawing {
    /// The number the next shape comes after.
    pub(super) base: u32,
    /// Whether the part has the `v:shapetype` of a note.
    pub(super) has_type: bool,
}

/// The cell whose note `start`, a `comment`, is, when its `ref` is one cell.
pub(super) fn cell_of(start: &BytesStart<'_>) -> Option<CellRef> {
    let range = CellRange::parse(attribute(start, "ref")?.trim()).ok()?;
    range.is_single_cell().then(|| range.first())
}

/// Which child that holds notes the name is.
fn child_of(name: &Resolved<'_, '_>) -> Option<Child> {
    if is_main(name, "authors") {
        Some(Child::Authors)
    } else {
        is_main(name, "commentList").then_some(Child::CommentList)
    }
}

/// Reads the part of the texts to its end: `None` when its root is not a
/// `comments`, when it has not one `authors` and after it one `commentList`, or
/// when an `mc:AlternateContent` is around one of them or a child of it.
pub(crate) fn comments(reader: &mut PartReader<'_>) -> Result<Option<Comments>, XmlStreamError> {
    let mut found = Comments::default();
    let mut wrapped = WrappedChildren::default();
    // The children that hold notes, in order; no more than say that there are more
    // than the two.
    let mut children = Vec::new();
    // The child of the root the reader is in.
    let mut inside = None;
    // The positions of the authors of comments with replies.
    let mut threads = BTreeSet::new();
    let mut author: Option<Author> = None;
    let mut is_root = false;
    let mut depth = 0_usize;
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf)?;
        let (start, opened) = match event {
            Event::Start(start) => (start, true),
            Event::Empty(start) => (start, false),
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 2 && author.take().is_some_and(|author| author.is_thread()) {
                    threads.insert(found.authors.saturating_sub(1));
                }
                continue;
            }
            Event::Eof => break,
            text => {
                author.iter_mut().for_each(|author| author.push(&text));
                continue;
            }
        };
        let name = reader.resolve_element(start.name());
        let kind = child_of(&name);
        let reach = kind.map(|kind| (kind, Reach::Children));
        wrapped.enter(&name, reach, (depth, opened), reader.offset());
        match depth {
            0 => is_root = is_main(&name, "comments"),
            1 => {
                if children.len() <= KINDS.len() {
                    children.extend(kind);
                }
                inside = kind;
            }
            2 if inside == Some(Child::Authors) && is_main(&name, "author") => {
                found.authors = found.authors.saturating_add(1);
                author = opened.then(Author::default);
            }
            2 if inside == Some(Child::CommentList) && is_main(&name, "comment") => {
                let by = attribute(&start, "authorId").and_then(|id| id.trim().parse().ok());
                let is_thread = by.is_some_and(|by: u32| threads.contains(&by));
                let cell = cell_of(&start);
                found.threaded.extend(cell.filter(|_| is_thread));
                found.noted.extend(cell);
            }
            _ => {}
        }
        depth += usize::from(opened);
    }
    let whole = is_root && children == KINDS && wrapped.first_of(&KINDS).is_none();
    Ok(whole.then_some(found))
}

/// Whether `element` has the name `local` in the namespace `namespace`.
pub(super) fn is_in(element: &Resolved<'_, '_>, namespace: &str, local: &str) -> bool {
    let bound = matches!(element.0, ResolveResult::Bound(Namespace(ns)) if ns == namespace);
    bound && element.1.as_ref() == local
}

/// The digits of the number of a shape, when `id` is the `id` of one.
fn digits(id: &str) -> Option<&str> {
    let digits = id.strip_prefix(SHAPE)?;
    let all = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    all.then_some(digits)
}

/// Reads the part of the frames to its end: `None` when its root is not an
/// `xml`, or when no numbers are left for the shapes of notes.
pub(crate) fn drawing(reader: &mut PartReader<'_>) -> Result<Option<Drawing>, XmlStreamError> {
    let mut found = Drawing {
        base: FIRST_BASE,
        has_type: false,
    };
    let (mut root, mut numbered) = (None, true);
    let mut buf = Vec::new();
    loop {
        let start = match reader.read_event_into(&mut buf)? {
            Event::Start(start) | Event::Empty(start) => start,
            Event::Eof => break,
            _ => continue,
        };
        let name = reader.resolve_element(start.name());
        root = root.or(Some(name.1.as_ref() == "xml"));
        let is_type = is_in(&name, VML, "shapetype");
        for held in start.attributes().flatten() {
            let is_id = held.key.as_ref() == "id";
            // The name alone first: looking up a prefix walks the bindings in scope.
            let named = is_id || held.key.local_name().as_ref() == "spid";
            if !named || !is_id && !is_in(&reader.resolve_attribute(held.key), OFFICE, "spid") {
                continue;
            }
            let value = held.normalized_value(XmlVersion::Implicit1_0);
            let value = value.unwrap_or_default();
            found.has_type |= is_type && is_id && value == SHAPE_TYPE;
            match digits(&value).map(str::parse::<u32>) {
                Some(Ok(number)) => found.base = found.base.max(number),
                Some(Err(_)) => numbered = false,
                None => {}
            }
        }
    }
    let whole = root == Some(true) && numbered && found.base.checked_add(MAX_ADDED).is_some();
    Ok(whole.then_some(found))
}

#[cfg(test)]
mod tests;
