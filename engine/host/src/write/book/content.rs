//! The ops that write the content of a sheet, as the [`Book`] applies them:
//! the sheet is looked up by its name, and the op is applied to the sheet the
//! session added (once the ops such a sheet does not take are refused, and
//! with the style names of the op resolved) or to the sheet the workbook had.
//! The cells whose strings were cut are then reported. What the op asks
//! of the workbook besides its sheet is then done (`asked.rs`).

use super::super::added::accepted;
use super::super::content_op::Content;
use super::super::links::resolved;
use super::super::op_run::Run;
use super::super::stop::Stop;
use super::super::styles::{Styles, styled};
use super::super::styles_part::Open;
use super::Book;
use super::asked::Asked;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_write::WriteLimits;

impl<R: Read + Seek> Book<'_, R> {
    /// Applies the content op `content`, named `name`, of line `line`.
    ///
    /// # Errors
    ///
    /// The `Stop` for an op that is not valid or that the sheet or the
    /// workbook refuses, and for the failure of the engine.
    pub(in super::super) fn content(
        &mut self,
        line: u64,
        name: &str,
        content: Content,
        styles: &mut Styles,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), Stop> {
        self.require_sheet(line, name)?;
        let strict = self.edit(limits, diagnostics)?.strict();
        let Content { sheet, op } = content;
        let asked = Asked::of(&op);
        let mut run = Run {
            line,
            op: name,
            cuts: Vec::new(),
            formulas: false,
        };
        let (sheet, outcome) = if let Some(added) = self.added.get_mut(&sheet) {
            let structure = self.structure.as_ref();
            let outcome = match accepted(op, strict, |link| resolved(link, &sheet, structure)) {
                Err((pointer, reason, hint)) => {
                    Err(Stop::refused(line, name, pointer, reason, hint))
                }
                Ok(op) => {
                    let open = Open {
                        package: &mut self.package,
                        strict,
                        limits,
                        diagnostics: &mut *diagnostics,
                        line,
                        op: name,
                    };
                    let results = !self.other_apps;
                    let resolved = (&mut *styles, &mut self.arrays);
                    styled(resolved, open, results, |lookups| {
                        added.apply(&mut run, op, lookups, &mut self.totals)
                    })
                }
            };
            (added.name.clone(), outcome)
        } else {
            let target = (sheet.as_str(), op);
            let outcome =
                self.existing_content(&mut run, target, styles, strict, limits, diagnostics);
            (sheet, outcome)
        };
        let formulas = run.formulas;
        run.truncations(&sheet, outcome.is_ok(), diagnostics);
        if formulas && outcome.is_ok() {
            self.recalculate();
        }
        outcome?;
        asked.carry_out(self.edit(limits, diagnostics)?, &sheet, line)
    }
}
