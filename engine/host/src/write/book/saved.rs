//! [`Book::saved`]: what is left of the workbook when the session saves it,
//! as the [`Edits`] to apply to its package and the sheets it has.

use super::super::added::Shared;
use super::super::existing::{Finished, Writer};
use super::super::links::{PlacedLink, WrittenLink};
use super::super::report::SheetEntry;
use super::super::spools::Spools;
use super::super::stop::Stop;
use super::super::styles::Styles;
use super::super::styles_part::Open;
use super::super::tables::PlacedTable;
use super::Book;
use super::added_sheets::key;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Package, PartName};
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::metadata::DynamicArray;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::structure::model::SheetKind;
use xlsx_graft_write::table::{NewTable, TableEdit};

/// The package of a [`Book`] and the edits to apply to it: the sheet ops (none
/// when no sheet op ran), then the tables and the links added to its sheets, then the edits
/// of the worksheets the workbook had,
/// in the order of their parts, then those of the parts of their tables, then the
/// removal of the cached values of the
/// worksheets in `cached`, then the pivot cache definitions whose data is on
/// the worksheets in `refreshed`, then the metadata of the dynamic arrays.
pub(in super::super) struct Edits<R> {
    pub(in super::super) package: Package<R>,
    pub(in super::super) structure: Option<StructureEdit<'static>>,
    /// The tables to add once the sheet ops are applied, before the edits of
    /// the worksheets, in the order of their ops.
    pub(in super::super) tables: Vec<SheetTable>,
    /// The links to add to each sheet that is given one, after the tables and
    /// before the edits of the worksheets.
    pub(in super::super) links: Vec<(SheetPlace, Vec<WrittenLink>)>,
    pub(in super::super) sheet_edits: Vec<SheetEdit>,
    /// The changes to the parts of the tables the workbook had, by the order of
    /// the worksheets; a part that two of them share has none.
    pub(in super::super) table_edits: Vec<TableEdit>,
    /// The worksheets the workbook had that no sheet op deleted, whose formula
    /// cells, and the cells inside the ranges of their array formulas, have
    /// their cached values removed: those of a session that wrote a formula, or
    /// a value to a worksheet the workbook had, when the targets name an
    /// application other than Excel; none otherwise.
    pub(in super::super) cached: Vec<PartName>,
    /// The worksheets the workbook had that no sheet op deleted, that the session
    /// wrote a value to: a `cell` op with a tag, an `addTable`, a `merge` with
    /// `clearValues`, an `appendRows` or a `replaceRows`, whether or not the op
    /// gave a row. The pivot cache definitions whose data is on one of them are
    /// set to be refreshed when the workbook is opened.
    pub(in super::super) refreshed: Vec<PartName>,
    /// The metadata of the dynamic arrays, when a formula used it.
    pub(in super::super) arrays: Option<DynamicArray>,
}

/// A table to add to a sheet of the workbook.
pub(in super::super) struct SheetTable {
    /// The line of its `addTable` op.
    pub(in super::super) line: u64,
    pub(in super::super) place: SheetPlace,
    pub(in super::super) table: NewTable,
}

/// The sheet something is added to when the workbook is saved.
#[derive(Clone)]
pub(in super::super) enum SheetPlace {
    /// The sheet of the name, which the session added, and its worksheet.
    Added(String, Shared),
    /// The worksheet of the position in [`Edits::sheet_edits`], and its part.
    Existing(usize, PartName),
}

/// The tables `tables` of the sheet `place`.
fn placed(tables: Vec<PlacedTable>, place: &SheetPlace) -> impl Iterator<Item = SheetTable> {
    tables.into_iter().map(|placed| SheetTable {
        line: placed.line,
        place: place.clone(),
        table: placed.table,
    })
}

/// What is written of `links`, those of each sheet, the sheets they go to named
/// as `structure` does; `None` has no link, as the op that adds one opens it.
///
/// # Errors
///
/// `hyperlink_sheet_deleted` at the first op, in the order of the lines, whose
/// link goes to a sheet that was deleted.
fn written(
    links: Vec<(SheetPlace, Vec<PlacedLink>)>,
    structure: Option<&StructureEdit<'_>>,
) -> Result<Vec<(SheetPlace, Vec<WrittenLink>)>, Stop> {
    let Some(structure) = structure else {
        return Ok(Vec::new());
    };
    let all = links.iter().flat_map(|(_, links)| links);
    let lost = all.filter(|link| link.is_lost(structure));
    if let Some(line) = lost.map(|link| link.line).min() {
        let reason = OpRefusal::HyperlinkSheetDeleted;
        let pointer = "/target/sheet";
        return Err(Stop::refused(line, "hyperlink", pointer, reason, ""));
    }
    let written = |links: Vec<PlacedLink>| {
        let links = links.into_iter().map(|link| link.written(structure));
        links.collect()
    };
    Ok((links.into_iter())
        .map(|(place, links)| (place, written(links)))
        .collect())
}

/// What the ops wrote to a worksheet the workbook had, to find the line and
/// the op a `cell_in_formula` refusal is reported at.
pub(in super::super) struct Written {
    /// The last op that wrote a value to each cell.
    pub(in super::super) cells: BTreeMap<CellRef, Writer>,
    /// The ranges the `merge` ops with `clearValues` cleared, each with the
    /// line of its op.
    pub(in super::super) clears: Vec<(CellRange, u64)>,
}

/// What the ops wrote to each worksheet the workbook had, by the worksheet's
/// part.
pub(in super::super) type CellLines = HashMap<PartName, Written>;

/// What is left of a [`Book`] to write: the package with the edits to apply
/// to it, the sheets the workbook has, the scratch storage the parts that
/// are large are held in, and the lines of the cells written.
pub(in super::super) struct Saved<'s, R> {
    pub(in super::super) edits: Edits<R>,
    pub(in super::super) sheets: Vec<SheetEntry>,
    pub(in super::super) spools: Spools<'s>,
    pub(in super::super) cell_lines: CellLines,
}

impl<'s, R: Read + Seek> Book<'s, R> {
    /// What the workbook is when the session saves it: the sheets added are
    /// finished, the cell formats the `cell` ops laid over those of the
    /// worksheets the workbook had are resolved in `styles` (which opens the
    /// styles part when it is not open), and the sheets the workbook has are
    /// listed.
    ///
    /// # Errors
    ///
    /// The `Stop` of a sheet added that cannot be finished, and of a worksheet
    /// the workbook had whose cell formats or merged ranges are refused. The
    /// worksheets are taken in the order of their parts, so the first that has
    /// a fault is the one reported. Then the refusal of a link to a sheet that
    /// was deleted.
    pub(in super::super) fn saved(
        mut self,
        styles: &mut Styles,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Saved<'s, R>, Stop> {
        let cached = self.cached();
        let mut tables = Vec::new();
        let mut links = Vec::new();
        // The first and last row written to each sheet added.
        let mut rows = BTreeMap::new();
        for sheet in self.added.finish()? {
            rows.insert(key(&sheet.name), sheet.rows);
            let place = SheetPlace::Added(sheet.name, sheet.shared);
            tables.extend(placed(sheet.tables, &place));
            links.push((place, sheet.links));
        }
        let strict = self.structure.as_ref().is_some_and(StructureEdit::strict);
        // In the order of the parts, so the edits are applied in that order.
        let mut sheet_edits = Vec::new();
        let mut table_edits = Vec::new();
        let mut cell_lines = CellLines::new();
        let mut written_rows = BTreeMap::new();
        let mut refreshed = Vec::new();
        for (index, sheet) in std::mem::take(&mut self.existing) {
            let mut open = Open {
                package: &mut self.package,
                strict,
                limits,
                diagnostics: &mut *diagnostics,
                line: 0,
                op: "cell",
            };
            let finished = sheet.finish(styles, &mut open)?;
            if wrote_values(&finished) {
                refreshed.push(finished.part.clone());
            }
            let place = SheetPlace::Existing(sheet_edits.len(), finished.part.clone());
            tables.extend(placed(finished.tables, &place));
            links.push((place, finished.links));
            let (cells, clears) = (finished.writers, finished.clears);
            cell_lines.insert(finished.part, Written { cells, clears });
            written_rows.extend(
                finished
                    .rows
                    .map(|written| (index, (written.op, written.rows))),
            );
            sheet_edits.push(finished.edit);
            table_edits.extend(finished.table_edits);
        }
        tables.sort_by_key(|table| table.line);
        let names: Vec<String> = match &self.structure {
            Some(edit) => edit.sheet_names().map(str::to_owned).collect(),
            None => names_without_sheet_ops(&mut self.package, limits),
        };
        let structure = self.structure.as_ref();
        let links = written(links, structure)?;
        let sheets: Vec<SheetEntry> = names
            .into_iter()
            .map(|name| match rows.get(&key(&name)) {
                Some(range) => SheetEntry::added(name, *range),
                None => {
                    let part = structure.and_then(|edit| edit.sheet_part(&name));
                    let written = part.and_then(|(index, _)| written_rows.get(&index));
                    SheetEntry::existing(name, written.copied())
                }
            })
            .collect();
        Ok(Saved {
            edits: Edits {
                package: self.package,
                structure: self.structure,
                tables,
                links,
                sheet_edits,
                table_edits,
                cached,
                refreshed,
                arrays: self.arrays.finish(),
            },
            sheets,
            spools: self.spools,
            cell_lines,
        })
    }
}

impl<R: Read + Seek> Book<'_, R> {
    /// The names of the parts of the worksheets the workbook had that it
    /// still has, when a formula was written and the targets name an
    /// application other than Excel; none otherwise.
    fn cached(&self) -> Vec<PartName> {
        let remaining = self.structure.iter().flat_map(|edit| {
            let found = edit.sheet_names().filter_map(|name| edit.sheet_part(name));
            found.collect::<Vec<_>>()
        });
        let parts = remaining
            .filter(|(_, kind)| *kind == SheetKind::Worksheet)
            .filter_map(|(index, _)| self.package.parts().get(index))
            .map(|part| part.name().clone());
        let wanted = self.recalculated && self.other_apps;
        parts.filter(|_| wanted).collect()
    }
}

/// Whether the session wrote a value to the worksheet whose edit is `finished`: a
/// `cell` op with a tag, an `addTable`, a `merge` with `clearValues`, or an
/// `appendRows` or `replaceRows` op (also one that gave no row). A format, a
/// height, a merged range, a width, a pane and a protection are not values.
fn wrote_values(finished: &Finished) -> bool {
    !finished.writers.is_empty() || !finished.clears.is_empty() || finished.rows.is_some()
}

/// The names of the sheets of a workbook no sheet op changed. The findings of
/// `Workbook::read` are pushed into a `Diagnostics` that is dropped: this read
/// only lists the sheet names for the result, and the session does not report
/// the findings of the input workbook. A workbook part that cannot be read
/// gives no names and does not refuse the save.
fn names_without_sheet_ops<R: Read + Seek>(
    package: &mut Package<R>,
    limits: &WriteLimits,
) -> Vec<String> {
    let opened = StructureEdit::open(package, limits, &mut Diagnostics::new());
    let edit = opened.ok().flatten();
    edit.iter()
        .flat_map(StructureEdit::sheet_names)
        .map(str::to_owned)
        .collect()
}
