//! The calls that set and remove a defined name, and the one of a sheet's
//! auto filter.
//!
//! A defined name is found by its name with the `_xHHHH_` escapes undone,
//! letter case aside, among the names of the same scope: a workbook may
//! write `Rate` as `R_x0061_te`. When a scope has several definitions of one
//! name, Excel keeps only the last (MS-OI29500 on §18.2.5, note n), so the
//! last is the one replaced, and a removal removes them all: if only the
//! last were removed, Excel would use the definition before it. Like the
//! sheet calls, each checks everything before it changes the state.

use super::StructureEdit;
use super::state::{NameEntry, Scope, State, Text};
use crate::formula::{is_blank, starts_with_equals};
use crate::sheet::CellRange;
use crate::structure::model::MAX_DEFINED_NAMES;
use crate::structure::names::has_forbidden;
use crate::structure::{
    SheetNameFault, StructureError, builtin_spelling, check_defined_name, sheet_prefix,
};
use crate::xstring::escaped;
use xlsx_graft_cell::CellRef;
use xlsx_graft_formula::analyze;

/// The built-in name of the range of a sheet's auto filter
/// (ECMA-376-1:2016 §18.2.5), which Excel writes with `hidden="1"`.
const FILTER_DATABASE: &str = "_xlnm._FilterDatabase";

impl State<'_> {
    /// Sets the defined name `name`, scoped to the sheet `scope` (the
    /// workbook when `None`), to `formula`: it replaces the last
    /// definition of the same name in the same scope, letter case aside, in
    /// the place it has, or else is written after the others.
    pub(super) fn set_defined_name(
        &mut self,
        name: &str,
        scope: Option<&str>,
        formula: &str,
    ) -> Result<(), StructureError> {
        check_defined_name(
            name,
            scope.is_some(),
            self.tables.get(&name.to_lowercase()).map(String::as_str),
        )?;
        let scope = self.scope_for(scope)?;
        let spelled = builtin_spelling(name).unwrap_or_else(|| name.to_owned());
        let hidden = spelled == FILTER_DATABASE;
        let written = escaped(&spelled);
        self.check_formula(formula)?;
        let folded = name.to_lowercase();
        let existing =
            (self.names.iter_mut()).rfind(|entry| entry.scope == scope && entry.folded == folded);
        match existing {
            Some(entry) => {
                entry.name_changed |= entry.written != written;
                entry.written = written;
                entry.hidden = hidden;
                entry.text = Text::Changed(formula.to_owned());
                entry.unresolved = None;
            }
            None => {
                let count = u64::try_from(self.names.len()).unwrap_or(u64::MAX);
                if count >= MAX_DEFINED_NAMES {
                    return Err(StructureError::DefinedNamesTooMany);
                }
                self.names.push(NameEntry {
                    written,
                    folded,
                    scope,
                    text: Text::Changed(formula.to_owned()),
                    origin: None,
                    name_changed: false,
                    hidden,
                    unresolved: None,
                });
            }
        }
        Ok(())
    }

    /// Removes every definition of the name `name`, letter case aside, scoped
    /// to the sheet `scope` (the workbook when `None`).
    pub(super) fn remove_defined_name(
        &mut self,
        name: &str,
        scope: Option<&str>,
    ) -> Result<(), StructureError> {
        let scope = self.scope_for(scope)?;
        let folded = name.to_lowercase();
        let before = self.names.len();
        self.names.retain(|entry| {
            let found = entry.scope == scope && entry.folded == folded;
            if found {
                self.removed_names.extend(entry.origin);
            }
            !found
        });
        if self.names.len() == before {
            return Err(StructureError::DefinedNameMissing {
                name: name.to_owned(),
            });
        }
        Ok(())
    }

    /// Sets the defined name of the auto filter of the sheet `sheet` to
    /// `range`, or removes it for `None`; a name that is not there is not an
    /// error. The sheet's name is checked only for a range, which is written
    /// with it, and only for the characters a formula cannot hold: a workbook
    /// may have a sheet whose name breaks another rule.
    pub(super) fn set_auto_filter(
        &mut self,
        sheet: &str,
        range: Option<CellRange>,
    ) -> Result<(), StructureError> {
        let Some(range) = range else {
            return match self.remove_defined_name(FILTER_DATABASE, Some(sheet)) {
                Err(StructureError::DefinedNameMissing { .. }) => Ok(()),
                removed => removed,
            };
        };
        let (_, found) = self.find_sheet(sheet)?;
        if has_forbidden(&found.name) {
            return Err(StructureError::SheetNameInvalid {
                name: found.name.clone(),
                reason: SheetNameFault::Character,
            });
        }
        let formula = format!(
            "{}!{}:{}",
            sheet_prefix(&found.name, None),
            absolute(range.first()),
            absolute(range.last())
        );
        self.set_defined_name(FILTER_DATABASE, Some(sheet), &formula)
    }

    /// The scope of the sheet `sheet`, the workbook's for `None`.
    fn scope_for(&self, sheet: Option<&str>) -> Result<Scope, StructureError> {
        sheet.map_or(Ok(Scope::Book), |name| {
            self.find_sheet(name)
                .map(|(_, sheet)| Scope::Sheet(sheet.key))
        })
    }

    /// Checks that `formula` has no leading `=`, is not blank, is read whole
    /// and names, of this workbook's sheets, only ones it has.
    fn check_formula(&self, formula: &str) -> Result<(), StructureError> {
        let read = analyze(&escaped(formula));
        if starts_with_equals(&read) {
            return Err(StructureError::FormulaLeadingEquals {
                formula: formula.to_owned(),
            });
        }
        // A definedName with no formula is not written.
        if is_blank(formula) || !read.facts.malformed.is_empty() {
            return Err(StructureError::FormulaMalformed {
                formula: formula.to_owned(),
            });
        }
        let named = (read.facts.sheet_prefixes.iter())
            .filter(|prefix| prefix.book.is_none())
            .flat_map(|prefix| std::iter::once(&prefix.first).chain(prefix.last.as_ref()));
        for sheet in named {
            if self.find_sheet(sheet).is_err() {
                return Err(StructureError::FormulaSheetMissing {
                    formula: formula.to_owned(),
                    sheet: sheet.clone(),
                });
            }
        }
        Ok(())
    }
}

impl StructureEdit<'_> {
    /// Sets the defined name that holds the range of the auto filter of the
    /// sheet `sheet` (letter case aside) to `range`, or removes it for `None`:
    /// `_xlnm._FilterDatabase`, scoped to the sheet and hidden, as Excel writes
    /// it. Removing a name that the sheet does not have changes nothing. The
    /// `autoFilter` of the worksheet is written by
    /// [`NewWorksheet::auto_filter`](crate::sheet::NewWorksheet::auto_filter)
    /// or [`SheetEdit::set_auto_filter`](crate::sheet::SheetEdit::set_auto_filter).
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], and for a range:
    ///
    /// - [`StructureError::SheetNameInvalid`] with
    ///   [`SheetNameFault::Character`] when the sheet's name holds a character
    ///   no sheet name may hold (one of `[ ] : * ? / \`), because the formula
    ///   of the defined name could not name the sheet. A name that breaks
    ///   another rule, such as one longer than 31 UTF-16 code units, is taken;
    /// - [`StructureError::DefinedNameTable`] when a table of the workbook has
    ///   the name `_xlnm._FilterDatabase`, letter case aside;
    /// - [`StructureError::DefinedNamesTooMany`] when the sheet has no such
    ///   defined name and the workbook holds the most names.
    ///
    /// Nothing changes when an error is returned.
    pub fn set_auto_filter(
        &mut self,
        sheet: &str,
        range: Option<CellRange>,
    ) -> Result<(), StructureError> {
        self.state.set_auto_filter(sheet, range)
    }
}

/// The absolute A1 reference of `cell`, such as `$A$1`.
fn absolute(cell: CellRef) -> String {
    let text = cell.to_string();
    let column = text.trim_end_matches(|c: char| c.is_ascii_digit());
    format!("${column}${}", cell.row())
}
