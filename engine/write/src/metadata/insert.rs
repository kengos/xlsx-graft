//! [`Insert`]: the metadata part written again with the type, the future
//! metadata and the cell metadata of a dynamic array added, as a
//! [`Plan`] says, and every other event as it came.
//!
//! What is added is written with the prefix of the root (`x:bk` under
//! `x:metadata`), and the `bk` of the future metadata declares the namespace
//! of `dynamicArrayProperties` (`xmlns:xda`) on its own element, so the
//! root's declarations are not changed. The `count` of an element that is
//! appended to is written again when it has one.

use super::blank::TYPE;
use super::scan::{Change, Plan};
use crate::structure::with_attributes;
use crate::{PartRewriter, WriteError, WriteLimits};
use std::io::{BufRead, Write};
use xlsx_graft_diagnostics::{Diagnostic, Echo, SchemaReason};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::{BytesEnd, BytesStart, Event};

/// The three elements a plan adds to.
#[derive(Clone, Copy)]
enum Kind {
    Types,
    Future,
    Cell,
}

const KINDS: [Kind; 3] = [Kind::Types, Kind::Future, Kind::Cell];

impl Kind {
    fn local(self) -> &'static str {
        match self {
            Self::Types => "metadataTypes",
            Self::Future => "futureMetadata",
            Self::Cell => "cellMetadata",
        }
    }

    /// The attributes of the element when it is written whole.
    fn attributes(self) -> &'static str {
        match self {
            Self::Types | Self::Cell => r#" count="1""#,
            Self::Future => r#" name="XLDAPR" count="1""#,
        }
    }

    /// The `metadataType` or the `bk` the element gets, under the prefix `p`.
    fn item(self, p: &str, plan: &Plan) -> String {
        let Plan { t, v, .. } = plan;
        match self {
            Self::Types => format!("<{p}metadataType {TYPE}/>"),
            Self::Future => format!(
                concat!(
                    // The `ext` of `dynamicArrayProperties` (MS-XLSX, the
                    // `dynamicArrayProperties` element): see `blank.rs`.
                    r#"<{p}bk><{p}extLst><{p}ext uri="{{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}}">"#,
                    r#"<xda:dynamicArrayProperties xmlns:xda="{xda}" fDynamic="1" fCollapsed="0"/>"#,
                    "</{p}ext></{p}extLst></{p}bk>",
                ),
                xda = super::XDA,
                p = p,
            ),
            Self::Cell => format!(r#"<{p}bk><{p}rc t="{t}" v="{v}"/></{p}bk>"#),
        }
    }

    /// The whole element with its one item.
    fn element(self, p: &str, plan: &Plan) -> String {
        let (local, attributes) = (self.local(), self.attributes());
        format!(
            "<{p}{local}{attributes}>{}</{p}{local}>",
            self.item(p, plan)
        )
    }

    fn change(self, plan: &Plan) -> Option<Change> {
        match self {
            Self::Types => plan.types,
            Self::Future => plan.future,
            Self::Cell => plan.cell,
        }
    }
}

/// Writes a metadata part with what a [`Plan`] adds.
pub(super) struct Insert {
    pub(super) plan: Plan,
    /// The limits the part is read under.
    pub(super) limits: WriteLimits,
}

/// The rewriter the part is written with.
type Rw<'a> = XmlRewriter<&'a mut dyn BufRead, &'a mut dyn Write>;

/// The walk through the part.
struct Run<'a> {
    plan: &'a Plan,
    rw: Rw<'a>,
    /// What is still to be written, by [`Kind`].
    todo: [Option<Change>; 3],
    /// The root's prefix with its `:`, `""` when it has none.
    prefix: String,
    /// How many elements are open.
    depth: usize,
    /// How many children of the root have started.
    children: usize,
    /// The child that is open and gets an item at its end.
    open: Option<Kind>,
}

impl PartRewriter for Insert {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let plan = &self.plan;
        let mut run = Run {
            plan,
            rw: XmlRewriter::new(original, out, &self.limits.xml),
            todo: KINDS.map(|kind| kind.change(plan)),
            prefix: String::new(),
            depth: 0,
            children: 0,
            open: None,
        };
        let mut buf = Vec::new();
        while let Some(event) = run.rw.next(&mut buf)? {
            run.event(event)?;
        }
        Ok(())
    }
}

impl Run<'_> {
    /// Writes `event`, which the XML reader has just read, and what the plan
    /// adds at its place.
    fn event(&mut self, event: Event<'_>) -> Result<(), WriteError> {
        let before = self.depth;
        match event {
            Event::Start(start) if before == 0 => {
                self.take_prefix(&start);
                self.depth = 1;
                self.rw.write(Event::Start(start))?;
            }
            Event::Empty(start) if before == 0 => {
                self.take_prefix(&start);
                let end = BytesEnd::new(start.name().as_ref().to_owned());
                self.rw.write(Event::Start(start))?;
                self.end_of_root()?;
                self.rw.write(Event::End(end))?;
            }
            Event::Start(start) if before == 1 => {
                self.depth = 2;
                self.child(start, true)?;
            }
            Event::Empty(start) if before == 1 => self.child(start, false)?,
            Event::End(end) if before == 2 => {
                if let Some(kind) = self.open.take() {
                    self.write_item(kind)?;
                }
                self.depth = 1;
                self.rw.write(Event::End(end))?;
            }
            Event::End(end) if before == 1 => {
                self.end_of_root()?;
                self.depth = 0;
                self.rw.write(Event::End(end))?;
            }
            Event::Start(start) => {
                self.depth = self.depth.saturating_add(1);
                self.rw.write(Event::Start(start))?;
            }
            Event::End(end) => {
                self.depth = self.depth.saturating_sub(1);
                self.rw.write(Event::End(end))?;
            }
            other => self.rw.write(other)?,
        }
        Ok(())
    }

    /// Takes the prefix of the root `start`.
    fn take_prefix(&mut self, start: &BytesStart<'_>) {
        let name = start.name();
        let name = name.as_ref();
        let colon = name.find(':').map_or(0, |at| at.saturating_add(1));
        self.prefix = name.get(..colon).unwrap_or_default().to_owned();
    }

    /// Writes a child of the root (`opened`: its start tag, else an empty
    /// element), after the elements the plan adds before it.
    fn child(&mut self, start: BytesStart<'_>, opened: bool) -> Result<(), WriteError> {
        let index = self.children;
        self.children = self.children.saturating_add(1);
        self.insert_due(index)?;
        let mut appended = None;
        for (todo, kind) in self.todo.iter_mut().zip(KINDS) {
            match *todo {
                Some(Change::Append { child, count }) if child == index => {
                    appended = Some((kind, count));
                    *todo = None;
                }
                _ => {}
            }
        }
        let Some((kind, count)) = appended else {
            let event = if opened {
                Event::Start(start)
            } else {
                Event::Empty(start)
            };
            return Ok(self.rw.write(event)?);
        };
        let end = BytesEnd::new(start.name().as_ref().to_owned());
        let start = match count {
            Some(count) => with_attributes(&start, &[("count", Some(&count.to_string()))]),
            None => start.into_owned(),
        };
        self.rw.write(Event::Start(start))?;
        if opened {
            self.open = Some(kind);
        } else {
            self.write_item(kind)?;
            self.rw.write(Event::End(end))?;
        }
        Ok(())
    }

    /// Writes the item of `kind`.
    fn write_item(&mut self, kind: Kind) -> Result<(), WriteError> {
        let text = kind.item(&self.prefix, self.plan);
        Ok(self.rw.output_mut().write_all(text.as_bytes())?)
    }

    /// Writes the elements the plan adds before the child at `index`, in the
    /// order the schema gives them.
    fn insert_due(&mut self, index: usize) -> Result<(), WriteError> {
        let mut texts = Vec::new();
        for (todo, kind) in self.todo.iter_mut().zip(KINDS) {
            if matches!(*todo, Some(Change::Insert { before }) if before <= index) {
                *todo = None;
                texts.push(kind.element(&self.prefix, self.plan));
            }
        }
        for text in texts {
            self.rw.output_mut().write_all(text.as_bytes())?;
        }
        Ok(())
    }

    /// At the end of the root: writes what is still to be inserted. An item
    /// still to be appended is for a child the part does not have, so the
    /// part is not the one the plan was made from: it is refused.
    fn end_of_root(&mut self) -> Result<(), WriteError> {
        self.insert_due(usize::MAX)?;
        if self.todo.iter().any(Option::is_some) {
            return Err(WriteError::Invalid(Diagnostic::XmlSchemaInvalid {
                offset: self.rw.offset(),
                reason: SchemaReason::UnexpectedElement,
                name: Echo::new("metadata"),
            }));
        }
        Ok(())
    }
}
