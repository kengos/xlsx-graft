//! Writing the workbook of a session at its `save`: the dates of the core
//! properties, then the zip, to a file or to memory.

mod dates;
mod output;

use super::book::{Book, Saved};
use super::op::Properties;
use super::report::WriteReport;
use super::session::{Done, Session, Sink};
use dates::{refusal, set_dates};
use output::{outcome, output};
use std::io::{Read, Seek};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteError};

impl Session<'_> {
    /// Writes `book` into `sink`: the sheet ops it holds are applied, then the
    /// dates `properties` give are set, for the `save` on line `line`.
    pub(super) fn write<R: Read + Seek>(
        mut self,
        book: Book<R>,
        line: u64,
        properties: Properties,
        sink: Sink<'_>,
    ) -> Done {
        let limits = self.limits.edit;
        let Saved {
            package,
            structure,
            names,
        } = book.saved(&limits);
        let mut edit = PackageEdit::new(package);
        let refused = apply_structure(structure, &mut edit)
            .err()
            .or_else(|| set_dates(&mut edit, properties, &limits));
        if let Some(error) = refused {
            return self.stopped(refusal(error, line));
        }
        let written = output(sink, edit, &limits, self.fail_on, &mut self.diagnostics);
        let (error, wrote, bytes) = outcome(written);
        let report = WriteReport::finished(self.diagnostics, self.fail_on, error, wrote);
        Done {
            report: report.named(names),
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
