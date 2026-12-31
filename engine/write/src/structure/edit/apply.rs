//! [`StructureEdit::apply`]: the state written to a [`PackageEdit`] of the
//! package `open` read.
//!
//! In this order: the sheets added become parts with a relationship from the
//! workbook part; the parts of the sheets deleted and the parts that only they
//! target through relationships are removed (`cleanup.rs`), and the calcChain
//! part with them when a sheet that the opened workbook had is deleted or
//! `recalculate_on_load` was called; the formulas of the other parts are
//! rewritten for the renames and deletes made, the `tabSelected` of their
//! sheet views follows the active sheet and the sheets hidden, and what is
//! left as it was goes in the report (`parts.rs`);
//! the app part is rewritten without its sheet lists when sheets are added,
//! deleted, renamed or moved, not when only a state changes, and with its
//! `Application` set after `set_application` (`app.rs`); and the workbook part
//! is rewritten when anything in it changed (`rewrite.rs`), with
//! `fullCalcOnLoad` when a `#REF!` was written in any part or
//! `recalculate_on_load` was called.

use super::StructureEdit;
use super::app::AppRewriter;
use super::cleanup::removals;
use super::new_sheet::NewSheet;
use super::ns::{RELATIONSHIPS, WORKSHEET_MEDIA, flavor};
use super::parts;
use super::rewrite::{Plan, WorkbookRewriter};
use super::state::Origin;
use super::tabs::tab_changes;
use crate::structure::{AddedSheet, StructureReport};
use crate::{Link, LinkSource, PackageEdit, PartWriter, WriteError};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use xlsx_graft_package::{ContentType, PartName};

impl<'r> StructureEdit<'r> {
    /// Writes what the calls made to `edit`, an edit of the package this
    /// was opened from: the sheets added as parts, the parts of the sheets
    /// deleted left out, the formulas of the other parts rewritten for the
    /// sheets renamed and deleted, and the workbook part (and the app part)
    /// written again for what changed in them.
    ///
    /// The formulas of the places `xlsx_graft_formula::places` marks
    /// `Rewrite` get their sheet prefixes changed as a defined name's do. The
    /// parts are read only when a sheet was renamed or deleted, or the
    /// `tabSelected` of a sheet may change: when the active sheet of a view
    /// changed, every sheet part of the opened workbook still in the edit is
    /// read (and only those whose `tabSelected` changes are rewritten), and
    /// the parts of the sheets hidden in this edit are read too. When no sheet
    /// was renamed or deleted those parts are read for their `sheetView`s
    /// alone: formulas are not looked at and nothing is reported of them; a
    /// part that cannot be read is reported as `Unreadable`. A part with
    /// nothing changed is not rewritten. What it does not
    /// rewrite is kept as it is and is in the report that is returned, which
    /// also names each sheet added and its part
    /// ([`StructureReport::added_sheets`]).
    ///
    /// When the active sheet of a workbook view changed (`set_active_sheet`,
    /// or a hide or a delete that points the view at another sheet), the
    /// `sheetView` of that workbook view (its `workbookViewId`) in the new
    /// active sheet gets `tabSelected="1"` and the `sheetView` of that view
    /// in every other sheet of the opened workbook loses it. A sheet hidden
    /// loses `tabSelected` in every `sheetView` whose `workbookViewId` can be
    /// read. A sheet with no `sheetView` is not given one, and a sheet added is not changed.
    ///
    /// A sheet renamed or deleted, or a `tabSelected` changed, makes `apply`
    /// replace the parts of the package that hold a formula it rewrites or a
    /// `sheetView` it changes (worksheet, macrosheet, dialogsheet, chart,
    /// table and pivot cache definition parts, and the sheet parts of
    /// `tabSelected`), through
    /// `PackageEdit::replace`. When the caller replaces one of them too, the
    /// rewriters are chained in the order of the `replace` calls, as
    /// `PackageEdit::replace` says: each reads the output of the one before.
    ///
    /// Call `apply` before the caller's own `replace` of a part, so the
    /// caller's rewriter runs after the one `apply` gives. `apply` decides
    /// from the original part whether to rewrite it, so with its rewriter
    /// first, the decision and the rewriter's input are the same bytes. The
    /// sheet names in a formula the caller's rewriter writes are the names of
    /// the workbook as written (after the renames), and the rewriter of
    /// `apply` does not change them. In the reverse order the rewriter of
    /// `apply` would read that formula as one written before the renames and
    /// change it again: sheets `A` and `B` swap names, a formula the caller
    /// wrote that names the new `A` is rewritten by `apply` to name `B`. The
    /// caller that makes both `replace` calls keeps `apply` first.
    ///
    /// # Errors
    ///
    /// [`WriteError::GraphIncomplete`] when a sheet the opened workbook had was
    /// deleted, or `recalculate_on_load` was called on a workbook with a
    /// calcChain part, and the package's relationships were not all read, so
    /// the parts to remove are not known: nothing was done to `edit`.
    ///
    /// [`WriteError::Io`] when reading a part of the package fails.
    ///
    /// Any other [`WriteError`] is that of the `PackageEdit` call that refused
    /// a part (`PartExists` for a name the package holds, by
    /// `PackageEdit::add`), or that of a media type or part name this edit
    /// could not make (`PartExists`). `edit` may then hold part of the
    /// changes and must be dropped, except when the media type or the first
    /// sheet's part name could not be made: like `GraphIncomplete`, that is
    /// returned before anything is changed.
    pub fn apply<R: Read + Seek>(
        self,
        edit: &mut PackageEdit<'r, R>,
    ) -> Result<StructureReport, WriteError> {
        let Self {
            snapshot,
            mut state,
        } = self;
        let roots: Vec<usize> = (state.deleted.iter())
            .filter_map(|sheet| match sheet.origin {
                Origin::Original { part, .. } => Some(part),
                Origin::Added { .. } => None,
            })
            .collect();
        let drop_chain = !roots.is_empty() || state.recalculate;
        let removes = !roots.is_empty() || (state.recalculate && snapshot.calc_chain.is_some());
        if removes && !snapshot.graph_complete {
            return Err(WriteError::GraphIncomplete);
        }
        let strict = snapshot.workbook.strict();
        let folder = (snapshot.workbook_name.as_str().rsplit_once('/')).map_or("", |(dir, _)| dir);
        let rel_type = format!(
            "{}/worksheet",
            RELATIONSHIPS.get(flavor(strict)).unwrap_or(&"")
        );
        let media = media(WORKSHEET_MEDIA)?;
        let mut taken = snapshot.taken.clone();
        let mut rids = BTreeMap::new();
        let mut sheets_added = Vec::new();
        for entry in &state.sheets {
            let Origin::Added { index } = entry.origin else {
                continue;
            };
            let content = state.added.get_mut(index).and_then(Option::take);
            let writer: Box<dyn PartWriter + 'r> = content.unwrap_or(Box::new(NewSheet { strict }));
            let name = sheet_part(folder, &mut taken)?;
            let link = Link {
                source: LinkSource::Part(snapshot.workbook_name.clone()),
                rel_type: rel_type.clone(),
            };
            let id = edit.add(name.clone(), media.clone(), writer, Some(link))?;
            rids.insert(index, id.unwrap_or_default());
            sheets_added.push(AddedSheet::new(entry.name.clone(), name));
        }
        let removed = removals(&snapshot.graph, &roots, snapshot.calc_chain, drop_chain);
        for name in &removed {
            edit.remove(name)?;
        }
        let changes = std::mem::take(&mut state.changes);
        let ids = std::mem::take(&mut state.sheet_ids);
        state.show_first_visible(&snapshot.workbook);
        let tabs = tab_changes(&state, &snapshot.workbook);
        let found = parts::rewrite(edit, &snapshot, &state, (changes, ids), tabs, &removed)?;
        state.ref_written |= found.ref_written;
        let plan = Plan::build(&state, &snapshot.workbook, &rids);
        let app = (snapshot.app.as_ref()).map(|app| (app, plan.titles_changed() && app.has_titles));
        if let Some((app, titles)) = app.filter(|(_, titles)| *titles || state.application) {
            let limits = snapshot.limits;
            let application = state.application;
            let rewriter = AppRewriter {
                limits,
                titles,
                application,
            };
            edit.replace(&app.name, Box::new(rewriter))?;
        }
        if plan.changed() {
            let limits = snapshot.limits;
            let rewriter = WorkbookRewriter { plan, limits };
            edit.replace(&snapshot.workbook_name, Box::new(rewriter))?;
        }
        Ok(StructureReport::new(
            found.kept,
            found.omitted,
            sheets_added,
        ))
    }
}

/// The name of a new sheet part: `<folder>/worksheets/sheet<N>.xml`, `N` the
/// least positive number whose name is free: not in `taken` (as the key of a
/// name), its Relationships part's name not in `taken`, and no name in `taken`
/// below it as a folder (`sheet<N>.xml/...`). The name is added to `taken`.
fn sheet_part(folder: &str, taken: &mut BTreeSet<String>) -> Result<PartName, WriteError> {
    // Each name in `taken` rules out at most one number (the one whose part
    // name, Relationships part name or folder it is), so one of these is free.
    // The workbook part's own name in `taken` rules out no number (it is not
    // under `worksheets/`), so the bound has one candidate to spare.
    let last = taken.len().saturating_add(1);
    let mut found = None;
    for number in 1..=last {
        let name = part_name(&format!("{folder}/worksheets/sheet{number}.xml"))?;
        let key = name.key().to_owned();
        let folder_prefix = format!("{key}/");
        let in_folder = (taken.range(folder_prefix.clone()..).next())
            .is_some_and(|other| other.starts_with(&folder_prefix));
        let used =
            taken.contains(&key) || taken.contains(name.relationships_part().key()) || in_folder;
        if !used {
            taken.insert(key);
            found = Some(name);
            break;
        }
    }
    found.ok_or(WriteError::PartExists {
        name: folder.to_owned(),
    })
}

/// `value` as a media type.
///
/// # Errors
///
/// [`WriteError::PartExists`] naming `value`, when it is not one: the part
/// cannot be added under a type the package cannot hold.
pub(super) fn media(value: &str) -> Result<ContentType, WriteError> {
    let refused = || WriteError::PartExists {
        name: value.to_owned(),
    };
    ContentType::parse(value).ok_or_else(refused)
}

/// `path` as a part name.
///
/// # Errors
///
/// [`WriteError::PartExists`] naming `path`, when it is not one.
pub(super) fn part_name(path: &str) -> Result<PartName, WriteError> {
    let refused = |_| WriteError::PartExists {
        name: path.to_owned(),
    };
    PartName::parse(path).map_err(refused)
}
