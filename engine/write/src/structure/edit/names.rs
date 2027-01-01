//! The calls that set and remove a defined name.
//!
//! A defined name is found by its name with the `_xHHHH_` escapes undone,
//! letter case aside, among the names of the same scope: a workbook may
//! write `Rate` as `R_x0061_te`. When a scope has several definitions of one
//! name, Excel keeps only the last (MS-OI29500 on §18.2.5, note n), so the
//! last is the one replaced, and a removal removes them all: if only the
//! last were removed, Excel would use the definition before it. Like the
//! sheet calls, each checks everything before it changes the state.

use super::filter_name::FILTER_NAME;
use super::state::{NameEntry, Scope, State, Text};
use crate::formula::{is_blank, starts_with_equals};
use crate::structure::model::MAX_DEFINED_NAMES;
use crate::structure::{StructureError, builtin_spelling, check_defined_name};
use crate::xstring::escaped;
use std::sync::Arc;
use xlsx_graft_formula::analyze;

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
        check_defined_name(name, scope.is_some(), self.tables.find(name))?;
        let scope = self.scope_for(scope)?;
        let written = escaped(&builtin_spelling(name).unwrap_or_else(|| name.to_owned()));
        self.check_formula(formula)?;
        self.put_name(&written, name, scope, formula)
    }

    /// Gives the name `name` of the scope `scope`, written as `written`, the
    /// formula `formula`, both checked by the caller. The name of a filter is
    /// written hidden, as Excel writes it.
    pub(super) fn put_name(
        &mut self,
        written: &str,
        name: &str,
        scope: Scope,
        formula: &str,
    ) -> Result<(), StructureError> {
        let folded: Arc<str> = name.to_lowercase().into();
        let hidden = written == FILTER_NAME;
        let existing =
            (self.names.iter_mut()).rfind(|entry| entry.scope == scope && entry.folded == folded);
        match existing {
            Some(entry) => {
                entry.name_changed |= entry.written != written;
                entry.written = written.to_owned();
                entry.hidden = hidden;
                entry.text = Text::Changed(formula.to_owned());
                entry.unresolved = None;
            }
            None => {
                let count = u64::try_from(self.names.len()).unwrap_or(u64::MAX);
                if count >= MAX_DEFINED_NAMES {
                    return Err(StructureError::DefinedNamesTooMany);
                }
                self.names_held.insert((scope, Arc::clone(&folded)));
                self.names.push(NameEntry {
                    written: written.to_owned(),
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
        if self.drop_names(name, scope) {
            Ok(())
        } else {
            Err(StructureError::DefinedNameMissing {
                name: name.to_owned(),
            })
        }
    }

    /// Removes every definition of the name `name`, letter case aside, of the
    /// scope `scope`, and returns whether there was one.
    pub(super) fn drop_names(&mut self, name: &str, scope: Scope) -> bool {
        let folded = name.to_lowercase();
        self.drop_where(|entry| entry.scope == scope && *entry.folded == *folded)
    }

    /// Removes every defined name scoped to the sheet of the key `key`.
    pub(super) fn drop_names_of(&mut self, key: usize) {
        self.drop_where(|entry| entry.scope == Scope::Sheet(key));
    }

    /// Removes the defined names that are `dropped`, which takes all those of
    /// one name and scope or none, and returns whether there was one.
    fn drop_where(&mut self, dropped: impl Fn(&NameEntry) -> bool) -> bool {
        let before = self.names.len();
        self.names.retain(|entry| {
            let found = dropped(entry);
            if found {
                self.removed_names.extend(entry.origin);
                let held = (entry.scope, Arc::clone(&entry.folded));
                self.names_held.remove(&held);
            }
            !found
        });
        self.names.len() != before
    }

    /// Whether the name `name`, letter case aside, has a definition of one of
    /// the scopes `scopes`.
    pub(super) fn has_name(&self, name: &str, scopes: [Scope; 2]) -> bool {
        let folded: Arc<str> = name.to_lowercase().into();
        let mut held = scopes.into_iter().map(|scope| (scope, Arc::clone(&folded)));
        held.any(|name| self.names_held.contains(&name))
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
