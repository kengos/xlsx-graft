//! [`TableParts`]: the parts of the tables an edit adds, numbered.

use super::NewTable;
use super::new::TableContent;
use crate::part_names::{NumberedNames, media};
use crate::structure::{RELATIONSHIPS, flavor};
use crate::{Link, LinkSource, PackageEdit, WriteError};
use std::collections::BTreeSet;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;

/// The media type of a table part.
pub(crate) const TABLE_MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";

/// Adds the parts of new tables to an edit of a package. Take it from the
/// [`StructureEdit`](crate::structure::StructureEdit) of the same package
/// ([`table_parts`](crate::structure::StructureEdit::table_parts)) and give
/// every table of the edit to this one value: it holds which part numbers and
/// `id`s are taken.
#[derive(Debug)]
pub struct TableParts {
    names: NumberedNames,
    /// The `id`s of the tables of the workbook that was opened.
    ids: BTreeSet<u32>,
    /// The least `id` that may be free: every one before it is taken.
    next_id: u32,
    strict: bool,
}

impl TableParts {
    /// The parts to add in `tables` of `folder`, the folder of the workbook
    /// part, beside the part names `taken` and the table `ids`, in the Strict
    /// namespaces when `strict`.
    pub(crate) fn new(
        folder: &str,
        taken: BTreeSet<String>,
        ids: BTreeSet<u32>,
        strict: bool,
    ) -> Self {
        Self {
            names: NumberedNames::new(folder, "tables/table", taken),
            ids,
            next_id: 1,
            strict,
        }
    }

    /// Adds the part of `table` to `edit`, with a relationship from the
    /// worksheet part `sheet`, a part of the package or one added to `edit`
    /// before, and gives the `Id` of the relationship, for the `tableParts` of
    /// the worksheet. The part is `tables/table<N>.xml` in the folder of the
    /// workbook part. `N` and the table's `id` are the least numbers from 1
    /// that no part and no table of the opened workbook and none added before
    /// has; the number of a part the edit removes is not used again.
    ///
    /// # Errors
    ///
    /// The errors of [`PackageEdit::add`], such as
    /// [`WriteError::RelationshipsUnknown`] when the relationships of `sheet`
    /// were not all read.
    pub fn add<R: Read + Seek>(
        &mut self,
        edit: &mut PackageEdit<'_, R>,
        sheet: &PartName,
        table: NewTable,
    ) -> Result<String, WriteError> {
        let relationships = (RELATIONSHIPS.get(flavor(self.strict)).copied()).unwrap_or_default();
        let link = Link {
            source: LinkSource::Part(sheet.clone()),
            rel_type: format!("{relationships}/table"),
        };
        let name = self.names.next_name()?;
        let content = TableContent {
            table,
            id: self.next_free_id(),
            strict: self.strict,
        };
        let id = edit.add(name, media(TABLE_MEDIA)?, Box::new(content), Some(link))?;
        Ok(id.unwrap_or_default())
    }

    /// The least `id` that is free; it is not given again.
    fn next_free_id(&mut self) -> u32 {
        let id = (self.next_id..).find(|id| !self.ids.contains(id));
        let id = id.unwrap_or(u32::MAX);
        self.next_id = id.saturating_add(1);
        id
    }
}
