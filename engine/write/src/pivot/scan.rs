//! [`scan`]: a pivot cache definition read to its end, for whether its
//! root already has `refreshOnLoad` true and what its `worksheetSource`
//! names (ECMA-376-1:2016 §18.10.1.101).
//!
//! Nothing is held but the attributes of the first `worksheetSource` found
//! under a child `cacheSource` of the root (the schema allows one
//! `cacheSource`), so the memory does not depend on the size of the part.

use crate::structure::{MAIN, RELATIONSHIPS};
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::name::{Namespace, ResolveResult};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader, XmlVersion};

/// The attributes of a `worksheetSource` that name where the data is, for a
/// source in the same workbook as the pivot cache (it has no `r:id`).
#[derive(Debug, Default)]
pub(super) struct Source {
    /// The `name` of a table or defined name, `_xHHHH_` escapes as written.
    pub(super) name: Option<String>,
    /// The `sheet`, `_xHHHH_` escapes as written.
    pub(super) sheet: Option<String>,
}

/// What `scan` reads of a pivot cache definition.
#[derive(Debug, Default)]
pub(super) struct Scanned {
    /// Whether the root's `refreshOnLoad` is true (`1` or `true`).
    pub(super) already: bool,
    /// The first `worksheetSource` under a `cacheSource`; `None` when
    /// there is none, or it has an `r:id` (the data is in another workbook).
    pub(super) source: Option<Source>,
}

/// The state of the walk over the elements.
#[derive(Default)]
struct Walk {
    /// How many elements are open.
    depth: usize,
    /// Whether the last child of the root read is a `cacheSource`; the next
    /// child of the root, which is read at depth 1, sets it again.
    in_source: bool,
    /// Whether a `worksheetSource` was read.
    seen: bool,
    scanned: Scanned,
}

/// Reads the part to its end. `Ok(None)` when its root is not a
/// `pivotCacheDefinition` of the main namespace (Transitional or Strict, with
/// or without a prefix), which is not read further.
///
/// # Errors
///
/// The error of the reader: the XML is not well formed, or `R` fails.
pub(super) fn scan<R: std::io::BufRead>(
    reader: &mut XmlStreamReader<R>,
) -> Result<Option<Scanned>, XmlStreamError> {
    let mut walk = Walk::default();
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf)?;
        if matches!(event, Event::Eof) {
            return Ok(Some(walk.scanned));
        }
        match event {
            Event::Start(start) if !walk.enter(reader, &start) => return Ok(None),
            Event::Empty(start) if !walk.enter(reader, &start) => return Ok(None),
            Event::Start(_) => walk.depth += 1,
            Event::End(_) => walk.depth = walk.depth.saturating_sub(1),
            _ => {}
        }
    }
}

impl Walk {
    /// Reads the start tag `start` of an element at the depth `self.depth`;
    /// `false` for a root that is not a `pivotCacheDefinition` of the main
    /// namespace.
    fn enter<R: std::io::BufRead>(
        &mut self,
        reader: &XmlStreamReader<R>,
        start: &BytesStart<'_>,
    ) -> bool {
        let (namespace, local) = reader.resolve_element(start.name());
        let main = matches!(namespace, ResolveResult::Bound(Namespace(ns)) if MAIN.contains(&ns));
        let is = |name: &str| main && local.as_ref() == name;
        match self.depth {
            0 if !is("pivotCacheDefinition") => return false,
            0 => {
                let value = attribute(start, "refreshOnLoad");
                self.scanned.already =
                    value.is_some_and(|value| matches!(value.trim(), "1" | "true"));
            }
            1 => self.in_source = is("cacheSource"),
            2 if self.in_source && !self.seen && is("worksheetSource") => {
                self.seen = true;
                self.scanned.source = source(reader, start);
            }
            _ => {}
        }
        true
    }
}

/// The source `start` (a `worksheetSource`) names, `None` when it has an
/// `r:id`.
fn source<R: std::io::BufRead>(
    reader: &XmlStreamReader<R>,
    start: &BytesStart<'_>,
) -> Option<Source> {
    let external = start.attributes().flatten().any(|attribute| {
        let (resolved, local) = reader.resolve_attribute(attribute.key);
        let relationship =
            matches!(resolved, ResolveResult::Bound(Namespace(ns)) if RELATIONSHIPS.contains(&ns));
        relationship && local.as_ref() == "id"
    });
    (!external).then(|| Source {
        name: attribute(start, "name"),
        sheet: attribute(start, "sheet"),
    })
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
