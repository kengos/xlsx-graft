//! [`Sources`]: the sheets, tables and defined names of the workbook as
//! `PivotRefresh::open` read them, and which sheets, by their position in the
//! workbook, a pivot cache's `worksheetSource` is based on.
//!
//! Each sheet is held by its name in lower case, with its position in the
//! workbook and the index of its part in the package. A table is held by its
//! `name` and its `displayName`, with the positions of the sheets whose
//! Relationships part targets the table's part. A defined name is held by its
//! scope (the position of the sheet it is scoped to, or none) and its name,
//! with the ranges of sheet positions its formula names: one range for each
//! sheet prefix (a 3-D reference is one range, not one entry for each sheet
//! in it), sorted and merged where they overlap or touch. The names of tables
//! and defined names are held with their `_xHHHH_` escapes undone, in lower
//! case (`R_x0061_te` is held as `rate`).
//!
//! The memory is in proportion to the number of sheets and tables, the
//! relationships of the sheets and the defined names, with at most about half
//! the number of sheets in ranges for each defined name (and, while one formula
//! is read, in proportion to the length of the formula); it does not depend on
//! the rows. Checking one pivot cache against one defined name takes at most
//! as many range checks as the workbook has sheets.

use super::scan::Source;
use crate::structure::model::{Sheet, Workbook};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use std::ops::RangeInclusive;
use xlsx_graft_cell::unescaped;
use xlsx_graft_formula::analyze;
use xlsx_graft_package::{Package, Part, Relationship, Target};

/// The sheets the names of the workbook lead to.
#[derive(Debug)]
pub(super) struct Sources {
    /// The position of each sheet in the workbook, by its name in lower case.
    positions: BTreeMap<String, usize>,
    /// The index of each sheet's part in the package, by position.
    parts: Vec<usize>,
    /// The positions of the sheets that have each table, by the table's
    /// `name` and `displayName`, escapes undone, in lower case.
    tables: BTreeMap<String, BTreeSet<usize>>,
    /// The ranges of sheet positions the formula of each defined name names,
    /// by scope and by name, escapes undone, in lower case.
    names: BTreeMap<(Option<usize>, String), Vec<RangeInclusive<usize>>>,
}

impl Sources {
    /// The sources of `workbook`, read from `package`.
    pub(super) fn new<R: Read + Seek>(package: &Package<R>, workbook: &Workbook) -> Self {
        let sheets = workbook.sheets();
        let mut positions = BTreeMap::new();
        for (position, sheet) in sheets.iter().enumerate() {
            let name = sheet.name().to_lowercase();
            positions.entry(name).or_insert(position);
        }
        let mut sources = Self {
            positions,
            parts: sheets.iter().map(Sheet::part).collect(),
            tables: BTreeMap::new(),
            names: BTreeMap::new(),
        };
        sources.add_tables(package, workbook);
        sources.add_names(workbook);
        sources
    }

    /// Records the positions of the sheets that have each table: those whose
    /// Relationships part targets the table's part.
    fn add_tables<R: Read + Seek>(&mut self, package: &Package<R>, workbook: &Workbook) {
        let mut owners: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (position, &sheet) in self.parts.iter().enumerate() {
            let part = package.parts().get(sheet);
            let relationships = part.map(Part::relationships).unwrap_or_default();
            for target in relationships.iter().filter_map(internal) {
                owners.entry(target).or_default().push(position);
            }
        }
        for table in workbook.tables() {
            let owned = owners.get(&table.part()).into_iter().flatten();
            for &sheet in owned {
                for spelled in [table.name(), table.display_name()].into_iter().flatten() {
                    let folded = unescaped(spelled).to_lowercase();
                    let found = self.tables.entry(folded).or_default();
                    found.insert(sheet);
                }
            }
        }
    }

    /// Records the sheet positions the formula of each defined name names.
    fn add_names(&mut self, workbook: &Workbook) {
        for defined in workbook.defined_names() {
            let scope =
                (defined.local_sheet_id()).map(|id| usize::try_from(id).unwrap_or(usize::MAX));
            let ranges = self.sheets_of(defined.text());
            let key = (scope, unescaped(defined.name()).to_lowercase());
            // A defined name whose formula is malformed or names no sheet is
            // kept with no sheet ranges, so a table of the same name is not
            // looked up: defined names and table names share one namespace
            // in a workbook, and the defined name is what the name means.
            // The schema does not allow two names of one scope and one name;
            // when a workbook has them, the last is used, as Excel keeps
            // only the last (MS-OI29500 on §18.2.5, note n).
            self.names.insert(key, ranges);
        }
    }

    /// The ranges of sheet positions `formula` names, sorted and merged (see
    /// [`merged`]): those of its sheet prefixes that have no external book
    /// and name sheets of the workbook (from the first to the last sheet of a
    /// 3-D reference). No range (an empty `Vec`) for a formula that is
    /// malformed. A defined name `formula` names is not followed.
    pub(super) fn sheets_of(&self, formula: &str) -> Vec<RangeInclusive<usize>> {
        let read = analyze(formula);
        let mut found = Vec::new();
        if !read.facts.malformed.is_empty() {
            return found;
        }
        for prefix in (read.facts.sheet_prefixes.iter()).filter(|prefix| prefix.book.is_none()) {
            let first = self.position(&prefix.first);
            let last = (prefix.last.as_deref()).map(|last| self.position(last));
            match (first, last) {
                (Some(first), None) => found.push(first..=first),
                (Some(first), Some(Some(last))) => found.push(first.min(last)..=first.max(last)),
                _ => {}
            }
        }
        merged(found)
    }

    /// The positions of the sheets whose parts are in `parts` (indexes of the
    /// package's parts).
    pub(super) fn positions_of(&self, parts: &BTreeSet<usize>) -> BTreeSet<usize> {
        (self.parts.iter().enumerate())
            .filter(|(_, part)| parts.contains(part))
            .map(|(position, _)| position)
            .collect()
    }

    /// The position of the sheet `name`, compared without regard to letter case.
    fn position(&self, name: &str) -> Option<usize> {
        self.positions.get(&name.to_lowercase()).copied()
    }

    /// Whether `source` is based on one of the sheets at the positions
    /// `wanted` (from [`positions_of`](Self::positions_of)):
    ///
    /// - with a `name`: the defined name scoped to the sheet `sheet` names, if
    ///   it has `sheet` and the sheet has such a name; else the defined name
    ///   of the workbook; else the table whose `name` or `displayName` it is;
    /// - with only a `sheet`: that sheet;
    /// - with neither: no sheet.
    ///
    /// Names are compared with their `_xHHHH_` escapes undone, without regard
    /// to letter case, `name` and `sheet` of the source included. Of several
    /// definitions of one name in one scope, the last is used.
    pub(super) fn is_based_on(&self, source: &Source, wanted: &BTreeSet<usize>) -> bool {
        let position = (source.sheet.as_deref()).and_then(|sheet| self.position(&unescaped(sheet)));
        let Some(name) = source.name.as_deref() else {
            return position.is_some_and(|position| wanted.contains(&position));
        };
        let folded = unescaped(name).to_lowercase();
        let defined = |scope| self.names.get(&(scope, folded.clone()));
        let ranges =
            (position.and_then(|position| defined(Some(position)))).or_else(|| defined(None));
        if let Some(ranges) = ranges {
            return ranges
                .iter()
                .any(|span| wanted.range(span.clone()).next().is_some());
        }
        let owners = self.tables.get(&folded);
        owners.is_some_and(|positions| !positions.is_disjoint(wanted))
    }
}

/// The part `relationship` targets inside the package.
fn internal(relationship: &Relationship) -> Option<usize> {
    match relationship.target() {
        Target::Internal(index) => Some(*index),
        Target::External(_) => None,
    }
}

/// `ranges` sorted by their first position, with each range that overlaps or
/// touches the one before it joined to it: disjoint ranges with a position
/// between each two, so at most (sheets + 1) / 2 of them for a workbook of
/// that many sheets.
pub(super) fn merged(mut ranges: Vec<RangeInclusive<usize>>) -> Vec<RangeInclusive<usize>> {
    ranges.sort_by_key(|range| *range.start());
    let mut out: Vec<RangeInclusive<usize>> = Vec::new();
    for range in ranges {
        match out.last_mut() {
            Some(last) if *range.start() <= last.end().saturating_add(1) => {
                *last = *last.start()..=*last.end().max(range.end());
            }
            _ => out.push(range),
        }
    }
    out
}
