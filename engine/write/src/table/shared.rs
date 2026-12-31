//! [`SharedTables`]: the table parts of a package that more than one worksheet
//! targets. A workbook is not meant to have one: a table is of one sheet, and a
//! change that the rows of one sheet make to its part is wrong for the other.

use super::is_table;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};
use xlsx_graft_package::{Package, PartName, Target};

/// The table parts that more than one worksheet of a package targets, as the
/// package was opened: a worksheet that an edit deletes counts too. One
/// worksheet that targets a part more than once does not make it shared.
#[derive(Debug, Default)]
pub struct SharedTables {
    /// The [`PartName::key`] of each: two spellings of a name are one part.
    keys: HashSet<String>,
}

impl SharedTables {
    /// Reads the relationships of every part of `package` once: ask for it once
    /// for a package, not once for each worksheet.
    #[must_use]
    pub fn of<R: Read + Seek>(package: &Package<R>) -> Self {
        // The first part with a relationship to each table part.
        let mut sources = HashMap::new();
        let mut keys = HashSet::new();
        for (source, part) in package.parts().iter().enumerate() {
            for relationship in part.relationships().iter().filter(|found| is_table(found)) {
                if let Target::Internal(target) = relationship.target()
                    && *sources.entry(*target).or_insert(source) != source
                {
                    let shared = package.parts().get(*target);
                    keys.extend(shared.map(|part| part.name().key().to_owned()));
                }
            }
        }
        Self { keys }
    }

    /// Whether more than one worksheet targets `part`.
    #[must_use]
    pub fn has(&self, part: &PartName) -> bool {
        self.keys.contains(part.key())
    }
}

#[cfg(test)]
mod tests;
