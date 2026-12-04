//! The walk of the workbook rewriter through the workbook part: [`run`] reads
//! the part event by event, tracks which child of the root is open
//! ([`Section`]), and writes each event as it came or as the
//! [`Plan`](super::Plan) says, through the `impl Run` blocks of
//! `rewrite/sheets.rs`, `names.rs`, `insert.rs` and `views.rs`.

use super::Plan;
use super::sheets::Collected;
use crate::WriteError;
use std::io::{BufRead, Write};
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::name::{Namespace, ResolveResult};
use xlsx_graft_xml::{XmlLimits, XmlRewriter};

/// The element of the root that is open and being rewritten.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    None,
    Sheets,
    Names,
    Views,
}

/// The rewriter the part is written with.
pub(super) type Rw<'a> = XmlRewriter<&'a mut dyn BufRead, &'a mut dyn Write>;

/// The walk through the part.
pub(super) struct Run<'a> {
    pub(super) plan: &'a Plan,
    pub(super) rw: Rw<'a>,
    /// The root's prefix with its `:`, `""` when it has none.
    pub(super) prefix: String,
    /// The root's namespace.
    pub(super) namespace: String,
    /// How many elements are open.
    pub(super) depth: usize,
    pub(super) section: Section,
    /// The depth of an element dropped, until its end.
    pub(super) skipping: Option<usize>,
    /// Whether `definedNames` is still to be added.
    pub(super) pending_names: bool,
    /// Whether the `workbookView` of the plan is still to be written, in a
    /// `bookViews` the part has or one written before `sheets`.
    pub(super) pending_views: bool,
    /// Whether `calcPr` is still to be added.
    pub(super) pending_calc: bool,
    /// The position of the next `definedName` among the original ones.
    pub(super) name_index: usize,
    /// The position of the next `workbookView` among the original ones.
    pub(super) view_index: usize,
    pub(super) sheets: Collected,
}

/// Reads `original` and writes it to `out` as `plan` says.
pub(super) fn run(
    plan: &Plan,
    original: &mut dyn BufRead,
    out: &mut dyn Write,
    limits: &XmlLimits,
) -> Result<(), WriteError> {
    let mut run = Run {
        plan,
        rw: XmlRewriter::new(original, out, limits),
        prefix: String::new(),
        namespace: String::new(),
        depth: 0,
        section: Section::None,
        skipping: None,
        pending_names: plan.insert_names,
        pending_views: plan.insert_views.is_some(),
        pending_calc: plan.insert_calc,
        name_index: 0,
        view_index: 0,
        sheets: Collected::default(),
    };
    let mut buf = Vec::new();
    while let Some(event) = run.rw.next(&mut buf)? {
        run.event(event)?;
    }
    Ok(())
}

impl Run<'_> {
    /// Handles `event`, which the XML reader has just read.
    fn event(&mut self, event: Event<'_>) -> Result<(), WriteError> {
        let before = self.depth;
        match &event {
            Event::Start(_) => self.depth = self.depth.saturating_add(1),
            Event::End(_) => self.depth = self.depth.saturating_sub(1),
            _ => {}
        }
        if let Some(open) = self.skipping {
            let closes = matches!(event, Event::End(_)) && before == open;
            self.skipping = self.skipping.filter(|_| !closes);
            return Ok(());
        }
        if self.section == Section::Sheets {
            return self.collect(event, before);
        }
        let handled = match &event {
            Event::Start(start) if before == 0 => {
                self.root(start);
                false
            }
            Event::Start(start) => self.open(before, start, true)?,
            Event::Empty(start) => self.open(before, start, false)?,
            Event::End(_) => self.close(before)?,
            _ => false,
        };
        if !handled {
            self.rw.write(event)?;
        }
        Ok(())
    }

    /// Takes the prefix and the namespace of the root `start`.
    fn root(&mut self, start: &BytesStart<'_>) {
        let name = start.name();
        let name = name.as_ref();
        let colon = name.find(':').map_or(0, |at| at.saturating_add(1));
        self.prefix = name.get(..colon).unwrap_or_default().to_owned();
        let (resolved, _) = self.rw.resolve_element(start.name());
        self.namespace = namespace(&resolved).unwrap_or_default().to_owned();
    }

    /// The local name of `start` when it is in the root's namespace.
    pub(super) fn local(&self, start: &BytesStart<'_>) -> Option<String> {
        let (resolved, local) = self.rw.resolve_element(start.name());
        let ours = namespace(&resolved) == Some(self.namespace.as_str());
        ours.then(|| local.as_ref().to_owned())
    }

    /// Handles an element start (`opened`) or an empty element at depth
    /// `before`. Whether the element was handled (written in a new form or left
    /// out), so the event is not written as it came.
    fn open(
        &mut self,
        before: usize,
        start: &BytesStart<'_>,
        opened: bool,
    ) -> Result<bool, WriteError> {
        let local = self.local(start);
        let local = local.as_deref();
        match (before, self.section, local) {
            (1, _, local) => self.child(start, local.unwrap_or_default(), opened),
            (2, Section::Names, Some("definedName")) => self.name(start, opened),
            (2, Section::Views, Some("workbookView")) => self.view(start, opened),
            _ => Ok(false),
        }
    }

    /// Handles the end of an element at depth `before`.
    fn close(&mut self, before: usize) -> Result<bool, WriteError> {
        if before == 1 {
            self.insert_pending(None)?;
        }
        if before == 2 && self.section == Section::Names {
            self.write_added()?;
        }
        if before == 2 {
            self.section = Section::None;
        }
        Ok(false)
    }

    /// Handles a child of the root whose local name is `local`.
    fn child(
        &mut self,
        start: &BytesStart<'_>,
        local: &str,
        opened: bool,
    ) -> Result<bool, WriteError> {
        self.pending_calc &= local != "calcPr";
        self.insert_pending(Some(local))?;
        match local {
            "sheets" if opened && self.plan.sheets.is_some() => {
                self.section = Section::Sheets;
                Ok(false)
            }
            "definedNames" if self.plan.names_changed => self.names_start(start, opened),
            // An empty `bookViews` has no views to hold the section open for,
            // and the section ends at the next end of a child of the root.
            "bookViews" => {
                self.section = Section::Views;
                self.views_start(start, opened)
            }
            "calcPr" if self.plan.full_calc => self.calc(start, opened),
            _ => Ok(false),
        }
    }
}

/// The namespace `resolved` binds, if it binds one.
pub(super) fn namespace<'a>(resolved: &ResolveResult<'a>) -> Option<&'a str> {
    match *resolved {
        ResolveResult::Bound(Namespace(ns)) => Some(ns),
        _ => None,
    }
}
