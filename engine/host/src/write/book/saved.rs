//! [`Book::saved`]: what is left of the workbook when the session saves it,
//! as the [`Edits`] to apply to its package and the sheets it has.

use super::super::existing::ExistingSheet;
use super::super::report::SheetEntry;
use super::super::spools::Spools;
use super::super::stop::Stop;
use super::Book;
use super::added_sheets::key;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Package;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::structure::StructureEdit;

/// The package of a [`Book`] and the edits to apply to it: the sheet ops (none
/// when no sheet op ran), then the edits of the worksheets the workbook had,
/// in the order of their parts.
pub(in super::super) struct Edits<R> {
    pub(in super::super) package: Package<R>,
    pub(in super::super) structure: Option<StructureEdit<'static>>,
    pub(in super::super) sheet_edits: Vec<SheetEdit>,
}

/// What is left of a [`Book`] to write: the package with the edits to apply
/// to it, the sheets the workbook has and the scratch storage the parts that
/// are large are held in.
pub(in super::super) struct Saved<'s, R> {
    pub(in super::super) edits: Edits<R>,
    pub(in super::super) sheets: Vec<SheetEntry>,
    pub(in super::super) spools: Spools<'s>,
}

impl<'s, R: Read + Seek> Book<'s, R> {
    /// What the workbook is when the session saves it: the sheets added are
    /// finished, and the sheets the workbook has are listed.
    ///
    /// # Errors
    ///
    /// The `Stop` of a sheet added that cannot be finished.
    pub(in super::super) fn saved(mut self, limits: &WriteLimits) -> Result<Saved<'s, R>, Stop> {
        let rows = self.added.finish()?;
        // In the order of the parts, so the edits are applied in that order.
        let sheet_edits = (self.existing.into_values())
            .map(ExistingSheet::finish)
            .collect::<Result<Vec<_>, _>>()?;
        let names: Vec<String> = match &self.structure {
            Some(edit) => edit.sheet_names().map(str::to_owned).collect(),
            None => names_without_sheet_ops(&mut self.package, limits),
        };
        let sheets = names.into_iter().map(|name| match rows.get(&key(&name)) {
            Some(range) => SheetEntry::added(name, *range),
            None => SheetEntry::existing(name),
        });
        Ok(Saved {
            edits: Edits {
                package: self.package,
                structure: self.structure,
                sheet_edits,
            },
            sheets: sheets.collect(),
            spools: self.spools,
        })
    }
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
