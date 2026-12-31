//! The ops that write the content of a sheet, as the [`Book`] applies them:
//! the sheet is looked up by its name, and the op is applied to the sheet the
//! session added (once the ops such a sheet does not take are refused, and
//! with the style names of the op resolved) or to the sheet the workbook had.
//! The cells whose strings were cut are then reported. The range of an
//! `autoFilter` op is also set as the defined name of the sheet's filter.

use super::super::added::accepted;
use super::super::content_op::{Content, ContentOp};
use super::super::op_run::Run;
use super::super::stop::Stop;
use super::super::styles::{Styles, styled};
use super::super::styles_part::Open;
use super::{Book, refusal};
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::CellRange;

impl<R: Read + Seek> Book<'_, R> {
    /// Applies the content op `content`, named `name`, of line `line`.
    ///
    /// # Errors
    ///
    /// The `Stop` for an op that is not valid or that the sheet refuses, and
    /// for the failure of the engine.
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
        let filter = match &op {
            ContentOp::AutoFilter(range) => Some(*range),
            _ => None,
        };
        let mut run = Run {
            line,
            op: name,
            cuts: Vec::new(),
            formulas: false,
        };
        let (sheet, outcome) = if let Some(added) = self.added.get_mut(&sheet) {
            let outcome = match accepted(op) {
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
        filter.map_or(Ok(()), |range| self.filter_name(line, &sheet, range))
    }

    /// Sets the defined name of the filter of the sheet `sheet` to `range`, or
    /// removes it, for the `autoFilter` op of line `line`. `self.structure` is
    /// `Some` when this method is called: `content` opens it.
    ///
    /// # Errors
    ///
    /// `defined_names_too_many`, about no key of the op.
    fn filter_name(
        &mut self,
        line: u64,
        sheet: &str,
        range: Option<CellRange>,
    ) -> Result<(), Stop> {
        (self.structure.iter_mut())
            .try_for_each(|edit| edit.set_filter_name(sheet, range))
            .map_err(|error| refusal::of_filter_name(&error, line))
    }
}
