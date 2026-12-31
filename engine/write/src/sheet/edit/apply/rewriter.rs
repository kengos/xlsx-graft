//! `SheetRewriter`: the `PartRewriter` that `SheetEdit::apply` gives
//! `PackageEdit::replace`. It streams the worksheet and writes each root child
//! a call changed by its concern, the kinds the part lacks where `ChildPlacer`
//! says, and every other byte as it was.

use super::super::SheetEdit;
use super::super::append::Appended;
use super::super::dimension;
use super::super::name::is_markup;
use super::super::pass::{copy, through};
use super::super::refuse::refuse;
use super::super::replace;
use super::super::table_parts::IdPrefixes;
use super::super::tag::{name_of, write_end};
use super::super::wrapped::classify;
use super::Rw;
use crate::WriteLimits;
use crate::error::WriteError;
use crate::part::PartRewriter;
use crate::sheet::{ChildPlacer, Due, RootChild, Slot, WorksheetChild};
use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::{BytesStart, Event};

/// Writes the part again with the edit's changes.
pub(super) struct SheetRewriter {
    edit: SheetEdit,
    placer: ChildPlacer,
    /// The root's prefix and `:`, or `""`, for the elements written new.
    prefix: String,
    /// The prefixes the root declares for the namespace of relationships.
    id_prefixes: IdPrefixes,
    /// The kinds that do not repeat of which an element came so far.
    seen: BTreeSet<WorksheetChild>,
    /// How many `mc:AlternateContent` children of the root came so far.
    wrappers: usize,
    /// How many `cols` came so far.
    col_elements: usize,
    /// The last column a `col` read covers (0 before the first).
    covered: u16,
}

impl SheetRewriter {
    pub(super) fn new(edit: SheetEdit) -> Self {
        Self {
            placer: ChildPlacer::new(edit.wanted()),
            edit,
            prefix: String::new(),
            id_prefixes: IdPrefixes::default(),
            seen: BTreeSet::new(),
            wrappers: 0,
            col_elements: 0,
            covered: 0,
        }
    }

    /// The limits the part is read under.
    fn limits(&self) -> WriteLimits {
        self.edit.limits
    }

    /// Notes the root's prefix and the prefixes it declares.
    fn root(&mut self, rw: &Rw<'_>, root: &BytesStart<'_>) {
        self.id_prefixes = IdPrefixes::of(&rw.resolve_element(root.name()).0, root);
        let name = name_of(root);
        self.prefix =
            (name.split_once(':')).map_or(String::new(), |(prefix, _)| format!("{prefix}:"));
    }

    /// The root ends (or is empty): writes what is due last.
    fn finish(&mut self, rw: &mut Rw<'_>) -> Result<(), WriteError> {
        for due in self.placer.finish() {
            self.write_due(rw, due)?;
        }
        Ok(())
    }

    /// Writes the kind `due.child` as a new element, when the part had none
    /// (and the kind is not edited where it stands).
    fn write_due(&mut self, rw: &mut Rw<'_>, due: Due) -> Result<(), WriteError> {
        let (edit, prefix) = (&mut self.edit, self.prefix.as_str());
        let out = rw.output_mut();
        match due.child {
            WorksheetChild::MergeCells if !due.found => edit.merges.write_new(out, prefix)?,
            WorksheetChild::Cols if !due.found => edit.columns.write_new(out, prefix)?,
            WorksheetChild::SheetData if !due.found => match edit.replaced.as_mut() {
                Some(rows) => replace::write_new(out, prefix, rows)?,
                None => {
                    let appended = Appended::pending(&mut edit.appended);
                    edit.rows.write_new(out, prefix, (&edit.cells, appended))?
                }
            },
            WorksheetChild::SheetViews if !due.found => edit.panes.write_new(out, prefix)?,
            WorksheetChild::SheetProtection => edit.protection.write_new(out, prefix)?,
            WorksheetChild::AutoFilter => edit.auto_filter.write_new(out, prefix)?,
            WorksheetChild::TableParts if !due.found => {
                (edit.table_parts).write_new(out, prefix, &self.id_prefixes)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// A child of the root: the element `start`, with an end tag of its own
    /// when `opened`.
    fn child(
        &mut self,
        rw: &mut Rw<'_>,
        start: BytesStart<'static>,
        opened: bool,
    ) -> Result<(), WriteError> {
        let offset = rw.offset();
        if is_markup(&rw.resolve_element(start.name()), "AlternateContent") {
            self.wrappers = self.wrappers.saturating_add(1);
            let filter = self.edit.auto_filter.refused_at(self.wrappers);
            let tables = self.edit.table_parts.refused_at(self.wrappers);
            if let Some(kind) = filter.or(tables) {
                return Err(refuse(offset, kind));
            }
        }
        let (child, held) = classify(rw, &start, opened)?;
        let placement = self.placer.start(child);
        for due in placement.due {
            self.write_due(rw, due)?;
        }
        match (placement.slot, child) {
            (Slot::Wanted, RootChild::Table(kind)) => {
                // The placer gives `Wanted` to each of the elements of a kind
                // that come one after another.
                if !kind.repeats() && !self.seen.insert(kind) {
                    return Err(refuse(offset, kind));
                }
                self.wanted(rw, kind, start, opened)
            }
            (Slot::Late | Slot::Wrapped, RootChild::Table(kind) | RootChild::Wrapped(kind)) => {
                Err(refuse(offset, kind))
            }
            _ => copy(rw, start, opened, held),
        }
    }

    /// The element `start` of the wanted kind `kind`.
    fn wanted(
        &mut self,
        rw: &mut Rw<'_>,
        kind: WorksheetChild,
        start: BytesStart<'static>,
        opened: bool,
    ) -> Result<(), WriteError> {
        let (edit, prefix) = (&mut self.edit, self.prefix.as_str());
        match kind {
            WorksheetChild::MergeCells => edit.merges.stream(rw, prefix, (start, opened)),
            WorksheetChild::Cols => {
                let index = self.col_elements;
                self.col_elements += 1;
                let at = (index, self.covered);
                self.covered = edit.columns.stream(rw, prefix, (start, opened), at)?;
                Ok(())
            }
            WorksheetChild::SheetData => match edit.replaced.as_mut() {
                Some(rows) => replace::stream(rw, prefix, rows, (start, opened)),
                None => {
                    let appended = Appended::pending(&mut edit.appended);
                    edit.rows
                        .stream(rw, prefix, (&edit.cells, appended), (start, opened))
                }
            },
            WorksheetChild::Dimension => {
                dimension::stream(rw, edit.dimension_change(), (start, opened))
            }
            WorksheetChild::SheetViews => edit.panes.stream(rw, prefix, (start, opened)),
            WorksheetChild::TableParts => {
                (edit.table_parts).stream(rw, &mut self.id_prefixes, (start, opened))
            }
            // The protection and the auto filter are written at their `Due`,
            // and a `sortState` that is wanted is left out.
            _ => through(rw, usize::from(opened), false),
        }
    }
}

impl PartRewriter for SheetRewriter {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rw: Rw<'_> = XmlRewriter::new(original, out, &self.limits().xml);
        let mut buf = Vec::new();
        // 0 outside the root, 1 inside it.
        let mut depth = 0;
        while let Some(event) = rw.next(&mut buf)? {
            match (depth, event) {
                (0, Event::Start(root)) => {
                    self.root(&rw, &root);
                    rw.write(Event::Start(root))?;
                    depth = 1;
                }
                (0, Event::Empty(root)) => {
                    self.root(&rw, &root);
                    let name = name_of(&root);
                    rw.write(Event::Start(root))?;
                    self.finish(&mut rw)?;
                    write_end(&mut rw, &name)?;
                }
                (1, Event::Start(child)) => self.child(&mut rw, child.into_owned(), true)?,
                (1, Event::Empty(child)) => self.child(&mut rw, child.into_owned(), false)?,
                (1, Event::End(root)) => {
                    self.finish(&mut rw)?;
                    rw.write(Event::End(root))?;
                    depth = 0;
                }
                (_, other) => rw.write(other)?,
            }
        }
        Ok(())
    }
}
