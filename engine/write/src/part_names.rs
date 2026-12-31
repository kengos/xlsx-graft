//! [`NumberedNames`]: the names of the parts an edit adds that end in a
//! number (`/xl/worksheets/sheet3.xml`), each the least number that is free,
//! the folder of a part, and the media types and part names made from text.

use crate::WriteError;
use std::collections::BTreeSet;
use xlsx_graft_package::{ContentType, PartName};

/// Gives the free names `<folder>/<stem><N>.xml`, `N` from 1 up.
#[derive(Debug)]
pub(crate) struct NumberedNames {
    folder: String,
    stem: &'static str,
    /// The keys of the names that are not free.
    taken: BTreeSet<String>,
    /// The number the search for the next name starts at: every number before
    /// it is taken.
    next: usize,
}

impl NumberedNames {
    /// The names in `folder` (a folder of part names, with no `/` at its end)
    /// that are not in `taken`, the keys of the names of the package: those of
    /// the parts an edit removed included, since `PackageEdit::add` refuses
    /// them.
    pub(crate) fn new(folder: &str, stem: &'static str, taken: BTreeSet<String>) -> Self {
        Self {
            folder: folder.to_owned(),
            stem,
            taken,
            next: 1,
        }
    }

    /// The next free name: its key is not taken, neither is the name of its
    /// Relationships part, and no name taken has it as a folder
    /// (`sheet<N>.xml/...`). It is not given again.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartExists`] when the folder cannot hold a part.
    pub(crate) fn next_name(&mut self) -> Result<PartName, WriteError> {
        // Each name taken rules out at most one number (the one whose part
        // name, Relationships part name or folder it is), so one of these is
        // free.
        let last = self.next.saturating_add(self.taken.len());
        let mut found = None;
        for number in self.next..=last {
            let name = part_name(&format!("{}/{}{number}.xml", self.folder, self.stem))?;
            if self.is_free(&name) {
                self.next = number.saturating_add(1);
                found = Some(name);
                break;
            }
        }
        found.ok_or(WriteError::PartExists {
            name: self.folder.clone(),
        })
    }

    fn is_free(&self, name: &PartName) -> bool {
        let below = format!("{}/", name.key());
        let folder = (self.taken.range(below.clone()..).next())
            .is_some_and(|other| other.starts_with(&below));
        let rels = name.relationships_part();
        !(folder || self.taken.contains(name.key()) || self.taken.contains(rels.key()))
    }
}

/// The folder of the part `name`, with no `/` at its end: `/xl` for
/// `/xl/workbook.xml`, and empty for a part at the root of the package.
pub(crate) fn folder_of(name: &PartName) -> &str {
    (name.as_str().rsplit_once('/')).map_or("", |(folder, _)| folder)
}

/// `value` as a media type.
///
/// # Errors
///
/// [`WriteError::PartExists`] naming `value`, when it is not one: the part
/// cannot be added under a type the package cannot hold.
pub(crate) fn media(value: &str) -> Result<ContentType, WriteError> {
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
pub(crate) fn part_name(path: &str) -> Result<PartName, WriteError> {
    let refused = |_| WriteError::PartExists {
        name: path.to_owned(),
    };
    PartName::parse(path).map_err(refused)
}

#[cfg(test)]
mod tests;
