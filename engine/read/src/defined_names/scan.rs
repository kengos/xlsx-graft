//! [`scan`]: the workbook part, in memory, read event by event for its
//! defined names. Only where each element stands is looked at: the shape of
//! the rest of the part was checked when the workbook was opened.

use super::{DefinedName, NameScope};
use crate::formula_text::FormulaBuffer;
use crate::schema::{NAMESPACES, boolean, is_space, namespace, resolve, unescaped};
use std::ops::ControlFlow;
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlReader, XmlVersion};

/// The `definedName` being read: what its attributes say, and its formula,
/// `None` once an element is found inside it.
type Open = Option<(DefinedName, Option<FormulaBuffer>)>;

/// Where the reading is.
#[derive(Default)]
struct Place {
    /// The root's namespace, when the root is a SpreadsheetML `workbook`.
    root: Option<&'static str>,
    /// How many elements are open.
    depth: u32,
    /// Whether the element open inside the root is its `definedNames`.
    in_names: bool,
}

/// Passes the defined names of `bytes` to `each` until the end of the part,
/// or until `each` breaks.
pub(super) fn scan(
    bytes: &[u8],
    limits: &XmlLimits,
    max_formula: usize,
    each: &mut dyn FnMut(DefinedName) -> ControlFlow<()>,
) -> Result<(), Diagnostic> {
    let mut reader = XmlReader::open(bytes, limits)?;
    let mut buf = Vec::new();
    let mut place = Place::default();
    let mut open: Open = None;
    loop {
        let event = reader.read_event_into(&mut buf)?;
        let opened = matches!(event, Event::Start(_));
        let ended = match event {
            Event::Start(start) | Event::Empty(start) => {
                place.start(&reader, &start, max_formula, &mut open);
                if opened {
                    place.depth = place.depth.saturating_add(1);
                    None
                } else {
                    place.end(&mut open)
                }
            }
            Event::End(_) => {
                place.depth = place.depth.saturating_sub(1);
                place.end(&mut open)
            }
            Event::Text(text) => add(&mut open, &text.xml10_content()),
            Event::CData(data) => add(&mut open, &data.xml10_content()),
            Event::GeneralRef(reference) => add(&mut open, &resolve(&reference)),
            Event::Eof => return Ok(()),
            _ => None,
        };
        if let Some(name) = ended
            && each(name).is_break()
        {
            return Ok(());
        }
        buf.clear();
    }
}

impl Place {
    /// Looks at the element `start`, which starts inside `depth` elements.
    fn start(
        &mut self,
        reader: &XmlReader<'_>,
        start: &BytesStart<'_>,
        max_formula: usize,
        open: &mut Open,
    ) {
        let (resolved, local) = reader.resolve_element(start.name());
        let bound = namespace(&resolved);
        let ns = NAMESPACES.into_iter().find(|&ns| Some(ns) == bound);
        let local = local.as_ref();
        match (self.depth, open) {
            (0, _) => self.root = ns.filter(|_| local == "workbook"),
            (1, _) => {
                self.in_names = self.root.is_some() && ns == self.root && local == "definedNames";
            }
            (2, open @ None) if self.in_names && ns == self.root && local == "definedName" => {
                *open = Some((defined(start), Some(FormulaBuffer::new(max_formula))));
            }
            (_, Some((_, formula))) => *formula = None,
            _ => {}
        }
    }

    /// The name of the `definedName` that the element ending inside `depth`
    /// elements ends, if it is one.
    fn end(&self, open: &mut Open) -> Option<DefinedName> {
        let (name, formula) = open.take_if(|_| self.depth == 2)?;
        Some(DefinedName {
            formula: formula.map(FormulaBuffer::finish),
            ..name
        })
    }
}

/// Adds `text` to the formula of the `definedName` `open`, if any. Returns
/// `None`, since text ends no `definedName`.
fn add(open: &mut Open, text: &str) -> Option<DefinedName> {
    if let Some((_, Some(formula))) = open {
        formula.push(text);
    }
    None
}

/// What the attributes of `start`, a `definedName`, say; its formula is not
/// read yet.
fn defined(start: &BytesStart<'_>) -> DefinedName {
    let sheet = attribute(start, "localSheetId").map(|id| id.trim_matches(is_space).parse());
    DefinedName {
        name: unescaped(&attribute(start, "name").unwrap_or_default()),
        scope: match sheet {
            None => NameScope::Book,
            Some(Ok(sheet)) => NameScope::Sheet(sheet),
            Some(Err(_)) => NameScope::Unreadable,
        },
        formula: None,
        hidden: attribute(start, "hidden").and_then(|value| boolean(&value)) == Some(true),
    }
}

/// The value of the attribute `name` of `start`, normalized.
fn attribute(start: &BytesStart<'_>, name: &str) -> Option<String> {
    (start.attributes().flatten())
        .find(|attribute| attribute.key.as_ref() == name)
        .and_then(|attribute| {
            let value = attribute.normalized_value(XmlVersion::Implicit1_0);
            value.ok().map(|value| value.into_owned())
        })
}
