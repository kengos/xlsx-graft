//! [`TableParts`]: the table parts an edit adds, each under a name and with an
//! `id` that nothing in the workbook has.

use super::NewTable;
use super::part::TablePart;
use crate::edit::Added;
use crate::structure::{RELATIONSHIPS, flavor, free_part, media};
use crate::{Link, LinkSource, PackageEdit, WriteError};
use std::collections::BTreeSet;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;

/// The media type of a table part.
const TABLE_MEDIA: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";

/// Adds table parts to a [`PackageEdit`] of the package a
/// [`StructureEdit`](crate::structure::StructureEdit) was opened from:
/// [`StructureEdit::table_parts`](crate::structure::StructureEdit::table_parts)
/// makes one, before the edit is applied.
///
/// A part is `tables/table<N>.xml` in the folder of the workbook part, `N` the
/// least number that no part of the opened workbook and no part added before
/// has (the name of a part that the edit removes stays taken), and the `id`
/// of its table is the least positive number that no table of the opened
/// workbook, on a sheet deleted or not, and none added before has.
#[derive(Debug)]
pub struct TableParts {
    strict: bool,
    /// The name of a part before its number.
    stem: String,
    /// The keys of the names that a part may not take.
    taken: BTreeSet<String>,
    /// The number to look for a free part name from.
    next_part: usize,
    /// The `id` of each table of the opened workbook.
    ids: BTreeSet<u32>,
    /// The number to look for a free `id` from.
    next_id: u32,
}

impl TableParts {
    /// For a workbook whose workbook part is in `folder`, Strict when
    /// `strict`, with the names `taken` and the tables' `ids`.
    pub(crate) fn new(
        folder: &str,
        strict: bool,
        taken: BTreeSet<String>,
        ids: BTreeSet<u32>,
    ) -> Self {
        Self {
            strict,
            stem: format!("{folder}/tables/table"),
            taken,
            next_part: 1,
            ids,
            next_id: 1,
        }
    }

    /// Adds the part of `table` to `edit`, with a relationship from the
    /// worksheet `sheet` (a part of the package, or one an earlier call of
    /// `edit` added). Returns the `Id` of the relationship, which the
    /// worksheet names in its `tableParts`:
    /// [`SheetEdit::add_table_part`](crate::sheet::SheetEdit::add_table_part)
    /// or [`NewWorksheet::table_parts`](crate::sheet::NewWorksheet::table_parts).
    ///
    /// # Errors
    ///
    /// The error of [`PackageEdit::add`]:
    /// [`WriteError::RelationshipsUnknown`] when the relationships of `sheet`
    /// are not all known.
    pub fn add<R: Read + Seek>(
        &mut self,
        edit: &mut PackageEdit<'_, R>,
        sheet: &PartName,
        table: NewTable,
    ) -> Result<String, WriteError> {
        let (name, number) = free_part((&self.stem, "xml"), self.next_part, &mut self.taken)?;
        self.next_part = number.saturating_add(1);
        while self.ids.contains(&self.next_id) {
            self.next_id = self.next_id.saturating_add(1);
        }
        let id = self.next_id;
        self.next_id = id.saturating_add(1);
        let base = RELATIONSHIPS.get(flavor(self.strict)).unwrap_or(&"");
        let link = Link {
            source: LinkSource::Part(sheet.clone()),
            rel_type: format!("{base}/table"),
        };
        let strict = self.strict;
        let part = Added {
            name,
            content_type: media(TABLE_MEDIA)?,
            writer: Box::new(TablePart { strict, id, table }),
        };
        edit.add_linked(part, link)
    }
}
