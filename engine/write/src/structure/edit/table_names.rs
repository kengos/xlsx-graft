//! [`TableNames`]: the names of the tables of the workbook, found letter case
//! aside.

use crate::structure::model::Table;
use std::collections::BTreeMap;
use xlsx_graft_cell::unescaped;

/// The names and the display names of the tables, their `_xHHHH_` escapes
/// undone, by their form in lower case: a call finds one without a look at
/// the others.
pub(super) struct TableNames {
    by_folded: BTreeMap<String, String>,
}

impl TableNames {
    /// The names of `tables`; of two that differ in letter case alone, the
    /// first.
    pub(super) fn new(tables: &[Table]) -> Self {
        let mut by_folded = BTreeMap::new();
        let names = tables
            .iter()
            .flat_map(|table| [table.name(), table.display_name()]);
        for name in names.flatten().map(unescaped) {
            by_folded.entry(name.to_lowercase()).or_insert(name);
        }
        Self { by_folded }
    }

    /// The name of a table that is `name`, letter case aside, as the table
    /// has it.
    pub(super) fn find(&self, name: &str) -> Option<&str> {
        self.by_folded.get(&name.to_lowercase()).map(String::as_str)
    }
}
