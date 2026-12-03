//! Writing the workbook of a session at its `save`: the rows and the layout
//! of the sheets added are finished, the sheet ops are applied, then the
//! edits of the worksheets the workbook had (the sheet ops first, as the
//! engine's `SheetEdit::apply` asks), the cell formats the ops used are
//! written into the styles part, then the dates of the core properties are set
//! and the zip is written, to a file or to memory.

mod dates;
mod output;

use super::book::{Book, Saved};
use super::op::Properties;
use super::report::WriteReport;
use super::session::{Done, Session};
use super::spools::Dest;
use super::stop::Stop;
use dates::{refusal, set_dates};
use output::{outcome, output};
use std::io::{Read, Seek};
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteError};

impl Session<'_> {
    /// Writes `book` to `dest`: the sheets added are finished, the sheet ops
    /// it holds are applied, the styles part is written, then the dates
    /// `properties` give are set, for the `save` on line `line`.
    pub(super) fn write<R: Read + Seek>(
        mut self,
        book: Book<'_, R>,
        line: u64,
        properties: Properties,
        dest: Dest<'_>,
    ) -> Done {
        let limits = self.limits.edit;
        let styles = std::mem::take(&mut self.styles);
        let saved = match book.saved(&limits) {
            Ok(saved) => saved,
            Err(stop) => return self.stopped(stop),
        };
        let Saved {
            mut package,
            structure,
            sheet_edits,
            sheets,
            mut spools,
        } = saved;
        let styles_part = styles.report(&mut package, &limits);
        let mut edit = PackageEdit::new(package);
        // The dates of `properties` are the only part of the save that a
        // workbook can refuse; an error of the sheet ops or of the styles
        // part is reported as the engine's failure.
        let failed = apply_structure(structure, &mut edit)
            .err()
            .or_else(|| apply_sheets(sheet_edits, &mut edit).err())
            .or_else(|| styles.write(&mut edit).err())
            .map(Stop::from);
        let stop = failed.or_else(|| {
            let refused = set_dates(&mut edit, properties, &limits);
            refused.map(|error| refusal(error, line))
        });
        if let Some(stop) = stop {
            return self.stopped(stop);
        }
        let written = output(
            dest,
            edit,
            &mut spools,
            &limits,
            self.fail_on,
            &mut self.diagnostics,
        );
        let (error, wrote, bytes) = outcome(written);
        let report = WriteReport::finished(self.diagnostics, self.fail_on, error, wrote);
        Done {
            report: report.described(sheets, styles_part),
            bytes,
        }
    }
}

/// Applies the sheet ops `structure` holds to `edit`, when a sheet op ran.
fn apply_structure<R: Read + Seek>(
    structure: Option<StructureEdit<'static>>,
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    structure.map_or(Ok(()), |structure| structure.apply(edit).map(drop))
}

/// Applies the edits `sheet_edits` of the worksheets the workbook had to
/// `edit`, in their order, after the sheet ops.
fn apply_sheets<R: Read + Seek>(
    sheet_edits: Vec<SheetEdit>,
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    sheet_edits
        .into_iter()
        .try_for_each(|sheet_edit| sheet_edit.apply(edit))
}
