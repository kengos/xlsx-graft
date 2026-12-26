//! Writing the workbook of a session at its `save`: the rows and the layout
//! of the sheets added are finished, the package edit is built (see
//! [`edited`](edited::edited)), and the zip is written, to a file or to memory.

mod cells;
mod check;
mod dates;
mod edited;
mod output;
mod rules;

use super::book::{Book, Saved};
use super::op::Properties;
use super::report::WriteReport;
use super::session::{Done, Session};
use super::spools::Dest;
use crate::save::SelfVerifyError;
use cells::cell_refusal;
pub(super) use check::Check;
use edited::edited;
use output::{outcome, output};
use rules::rule_refusal;
use std::io::{Read, Seek};

impl Session<'_> {
    /// Writes `book` to `dest`: the sheets added are finished, the package
    /// edit is built from the sheet ops and the worksheet edits `book` holds,
    /// the cell formats of `styles`, and the dates `properties` give, for the
    /// `save` on line `line`. A value a `cell` op wrote to a cell that a
    /// formula owns is refused when the worksheet is written, at the line of
    /// that op. A formula of a data validation that the sheet ops make too
    /// long is refused at the line of the op that added the rule.
    pub(super) fn write<R: Read + Seek>(
        mut self,
        book: Book<'_, R>,
        line: u64,
        properties: Properties,
        dest: Dest<'_>,
        check: Check,
    ) -> Done {
        let limits = self.limits.edit;
        let mut styles = std::mem::take(&mut self.styles);
        let saved = match book.saved(&mut styles, &limits, &mut self.diagnostics) {
            Ok(saved) => saved,
            Err(stop) => return self.stopped(stop),
        };
        let Saved {
            mut edits,
            sheets,
            mut spools,
            cell_lines,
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
            &check,
        );
        let refusal = match &written {
            Err(SelfVerifyError::Write(error)) => {
                cell_refusal(error, &cell_lines).or_else(|| rule_refusal(error))
            }
            _ => None,
        };
        if let Some(stop) = refusal {
            return self.stopped(stop);
        }
        let (error, mut saved) = outcome(written);
        let bytes = saved.as_mut().and_then(|saved| saved.bytes.take());
        let report = WriteReport::verified(self.diagnostics, self.fail_on, error, saved);
        Done {
            report: report.described(sheets, styles_part),
            bytes,
        }
    }
}
