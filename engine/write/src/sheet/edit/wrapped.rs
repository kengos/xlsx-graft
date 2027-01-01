//! What a child of the root is to the placer: a child of the table, an
//! `mc:AlternateContent` that wraps one (looked ahead to the first element
//! of its first `mc:Choice`), or another element. The look-ahead is a hint for
//! the placement. Which kinds a wrapper hides, in any place, is in
//! `wrapped/children.rs`, and [`SheetEdit::veiled`] says it.

mod children;

use super::SheetEdit;
use super::apply::Rw;
use super::name::{Resolved, child_kind, is_markup};
use crate::error::WriteError;
use crate::sheet::{RootChild, WorksheetChild};
use xlsx_graft_xml::events::{BytesStart, Event};

pub use children::Veiled;
pub(crate) use children::{Reach, WrappedChildren};

/// The kinds that a call for the filter of the sheet depends on: it changes
/// both.
pub(super) const FILTER: [WorksheetChild; 2] =
    [WorksheetChild::AutoFilter, WorksheetChild::SortState];

/// The kinds that adding a table depends on: it has a `tablePart` in the
/// `tableParts`, its range shares no cell with the filter or a merged range of
/// the sheet, and its header cells, and its last row when the caller gives
/// none, are among the rows.
pub(super) const BESIDE_TABLE: [WorksheetChild; 4] = [
    WorksheetChild::TableParts,
    WorksheetChild::AutoFilter,
    WorksheetChild::MergeCells,
    WorksheetChild::SheetData,
];

/// The kinds that a table which follows the rows written depends on: its new
/// range shares no cell with the filter or a merged range of the sheet, and
/// where the rows start is read of the rows the sheet has.
const BESIDE_ROWS: [WorksheetChild; 3] = [
    WorksheetChild::AutoFilter,
    WorksheetChild::MergeCells,
    WorksheetChild::SheetData,
];

/// How far a child of the root of the kind `kind` is read or rewritten. The
/// `ref` of an `autoFilter` is read and the element, as the `sortState` beside
/// it, is replaced or dropped whole. Excel keeps an `mc:AlternateContent` inside
/// both, for an icon filter or a sort by icon (MS-XLSX 2.2.4.12). Of a
/// `hyperlinks` each `hyperlink` is read by its start tag, and is kept or dropped
/// whole.
pub(super) fn reach(kind: WorksheetChild) -> Reach {
    match kind {
        WorksheetChild::AutoFilter | WorksheetChild::SortState => Reach::StartTag,
        WorksheetChild::Hyperlinks => Reach::Children,
        _ => Reach::Content,
    }
}

/// The most events looked ahead inside an `mc:AlternateContent`: past them
/// the wrapper is an [`RootChild::Other`]. The events are held until the
/// kind is known, so this bounds the memory a hostile part takes.
const MAX_EVENTS: usize = 256;

/// The events read after a child's start tag to tell what it is, which the
/// caller writes as they were, and how many elements are open after them
/// (the child itself counts).
pub(super) struct Held {
    pub(super) events: Vec<Event<'static>>,
    pub(super) depth: usize,
}

/// Whether the element `name` is an `mc:AlternateContent` that can hold
/// elements: one with an end tag, which `opened` says.
fn is_wrapper(name: &Resolved<'_, '_>, opened: bool) -> bool {
    opened && is_markup(name, "AlternateContent")
}

/// What the element `start` is as a child of the root, with the events read
/// to know it. `opened` is whether it has an end tag of its own.
///
/// # Errors
///
/// The error of the reader.
pub(super) fn classify(
    rw: &mut Rw<'_>,
    start: &BytesStart<'_>,
    opened: bool,
) -> Result<(RootChild, Held), WriteError> {
    let held = Held {
        events: Vec::new(),
        depth: usize::from(opened),
    };
    if let Some(kind) = child_kind(&rw.resolve_element(start.name())) {
        return Ok((RootChild::Table(kind), held));
    }
    if is_wrapper(&rw.resolve_element(start.name()), opened) {
        return look_ahead(rw, held);
    }
    Ok((RootChild::Other, held))
}

/// Reads the events of an `mc:AlternateContent` up to the start tag of the
/// first element in its first `mc:Choice`: that element's kind, in the
/// table, is what the wrapper holds.
fn look_ahead(rw: &mut Rw<'_>, mut held: Held) -> Result<(RootChild, Held), WriteError> {
    let mut buf = Vec::new();
    let mut kind = RootChild::Other;
    while held.events.len() < MAX_EVENTS
        && let Some(event) = rw.next(&mut buf)?
    {
        let verdict = match &event {
            Event::Start(start) => verdict(rw, held.depth, start, true),
            Event::Empty(start) => verdict(rw, held.depth, start, false),
            Event::End(_) => Some(RootChild::Other),
            _ => None,
        };
        held.depth = match &event {
            Event::Start(_) => held.depth.saturating_add(1),
            Event::End(_) => held.depth.saturating_sub(1),
            _ => held.depth,
        };
        held.events.push(event.into_owned());
        if let Some(found) = verdict {
            kind = found;
            break;
        }
    }
    Ok((kind, held))
}

/// What the element `start` settles when it comes at `depth` inside the
/// wrapper: nothing for the first `mc:Choice` (the look-ahead goes on into
/// it), the kind of the first element inside it, and `Other` for anything
/// else.
fn verdict(rw: &Rw<'_>, depth: usize, start: &BytesStart<'_>, opened: bool) -> Option<RootChild> {
    let resolved = rw.resolve_element(start.name());
    match depth {
        1 if opened && is_markup(&resolved, "Choice") => None,
        2 => Some(child_kind(&resolved).map_or(RootChild::Other, RootChild::Wrapped)),
        _ => Some(RootChild::Other),
    }
}

impl SheetEdit {
    /// The first of `kinds`, in the order of the part, that the part keeps in
    /// an `mc:AlternateContent`, or has one inside of: an element of the kind
    /// is in an `mc:Choice` or `mc:Fallback` that is not in an element of
    /// another kind, or an element of the kind that is a child of the root has
    /// an `mc:AlternateContent` with an end tag inside it, at any depth. One
    /// inside an `autoFilter` or a `sortState` does not count: these are read by
    /// their start tag alone, and Excel keeps an icon filter that way. In a
    /// `hyperlinks` only one that is a child of it counts.
    ///
    /// What the calls of a `SheetEdit` say of a kind
    /// ([`filter_range`](Self::filter_range),
    /// [`merged_ranges`](Self::merged_ranges), [`last_row`](Self::last_row)) is
    /// all the part holds of it only when this is `None` for the kind.
    #[must_use]
    pub fn veiled(&self, kinds: &[WorksheetChild]) -> Option<Veiled<WorksheetChild>> {
        self.wrapped.first_of(kinds)
    }

    /// Whether what a table that is given another range is compared with is all
    /// known: `false` for a part that has an `mc:AlternateContent` around its
    /// `autoFilter`, or around or inside its `mergeCells` or `sheetData`
    /// ([`veiled`](Self::veiled)), and for a sheet that has a table part whose
    /// `ref` is left out or is not a range.
    #[must_use]
    pub fn table_neighbors_known(&self) -> bool {
        self.all_tables_ranged && self.veiled(&BESIDE_ROWS).is_none()
    }
}
