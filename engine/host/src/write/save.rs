//! Writing the workbook of a session at its `save`: the rows and the layout
//! of the sheets added are finished, the package edit is built (see
//! [`edited`](edited::edited)), and the zip is written, to a file or to memory.

mod dates;
mod edited;
mod output;

use super::book::{Book, Saved};
use super::op::Properties;
use super::report::WriteReport;
use super::session::{Done, Session};
use super::spools::Dest;
use edited::edited;
use output::{outcome, output};
use std::io::{Read, Seek};

impl Session<'_> {
    /// Writes `book` to `dest`: the sheets added are finished, the package
    /// edit is built from the sheet ops and the worksheet edits `book` holds,
    /// the cell formats of `styles`, and the dates `properties` give, for the
    /// `save` on line `line`.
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
            mut edits,
            sheets,
            mut spools,
        } = saved;
        let styles_part = styles.report(&mut edits.package, &limits);
        let edit = match edited(edits, styles, properties, line, &limits) {
            Ok(edit) => edit,
            Err(stop) => return self.stopped(stop),
        };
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
