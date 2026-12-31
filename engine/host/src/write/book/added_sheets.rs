//! [`AddedSheets`]: the sheets the session added and has not deleted, found by
//! their names as the workbook compares them (letter case aside), and kept
//! under the name a `renameSheet` gave.

use super::super::added::AddedSheet;
use super::super::stop::Stop;
use super::super::tables::{Home, TableToAdd};
use super::super::totals::Totals;
use std::collections::BTreeMap;

/// The first and last row written to each sheet added, by the sheet's name in
/// lower case; `None` for a sheet that has no row.
pub(in super::super) type Rows = BTreeMap<String, Option<(u32, u32)>>;

/// The sheets added, by name in lower case.
#[derive(Default)]
pub(in super::super) struct AddedSheets<'s> {
    by_name: BTreeMap<String, AddedSheet<'s>>,
}

/// `name` as the engine compares sheet names.
pub(in super::super) fn key(name: &str) -> String {
    name.to_lowercase()
}

impl<'s> AddedSheets<'s> {
    /// Takes `sheet` in.
    pub(in super::super) fn insert(&mut self, sheet: AddedSheet<'s>) {
        self.by_name.insert(key(&sheet.name), sheet);
    }

    /// The sheet named `name`, when the session added it.
    pub(in super::super) fn get_mut(&mut self, name: &str) -> Option<&mut AddedSheet<'s>> {
        self.by_name.get_mut(&key(name))
    }

    /// The sheet named `old` is named `new`, when the session added it.
    pub(in super::super) fn rename(&mut self, old: &str, new: &str) {
        if let Some(mut sheet) = self.by_name.remove(&key(old)) {
            sheet.name = new.to_owned();
            self.insert(sheet);
        }
    }

    /// The sheet named `name` is deleted, when the session added it: what it
    /// held is no longer counted in `totals`.
    pub(in super::super) fn remove(&mut self, name: &str, totals: &mut Totals) {
        let removed = self.by_name.remove(&key(name));
        removed.iter().for_each(|sheet| totals.remove(sheet.held()));
    }

    /// Finishes each sheet, as the session saves: the rows written to each and
    /// the tables to add to them.
    ///
    /// # Errors
    ///
    /// The `Stop` of the first sheet, in the order of their names, that fails.
    pub(in super::super) fn finish(self) -> Result<(Rows, Vec<TableToAdd>), Stop> {
        let (mut rows, mut tables) = (Rows::new(), Vec::new());
        for (key, added) in self.by_name {
            let name = added.name.clone();
            let finished = added.finish()?;
            rows.insert(key, finished.rows);
            tables.extend(finished.tables.into_iter().map(|placed| TableToAdd {
                placed,
                home: Home::Added {
                    name: name.clone(),
                    sheet: finished.sheet.clone(),
                },
            }));
        }
        Ok((rows, tables))
    }
}
