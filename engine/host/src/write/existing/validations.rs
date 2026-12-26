//! The `dataValidation` and `removeDataValidation` ops of an
//! [`ExistingSheet`]: each is applied to the `SheetEdit` of the sheet when it
//! is read.

use super::ExistingSheet;
use crate::write::content_op::ValidationOp;
use crate::write::op_run::Run;
use crate::write::rules::{of_sheet, of_write, prepared};
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_write::sheet::CellRange;

impl ExistingSheet<'_> {
    /// Adds the rule of the op `run` to the sheet, which the workbook names
    /// `name`; `totals` counts the data validations of the session.
    ///
    /// # Errors
    ///
    /// The first of these that applies: the `Stop` of a rule the engine cannot
    /// write; `data_validations_too_many` when the session holds the most
    /// already; the `Stop` of a rule the sheet refuses.
    pub(super) fn add_validation(
        &mut self,
        run: &Run<'_>,
        op: &ValidationOp,
        name: &str,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let rule = prepared(run, op, name, self.system)?;
        totals.add_validation(run)?;
        let mut spools = self.maker.rule_spools();
        let added = self.edit.add_data_validation(&rule, &mut spools);
        added.map_err(|error| of_write(run, error))?;
        self.validations_added += 1;
        Ok(())
    }

    /// Removes the data validations inside `range`, those of the part and
    /// those the session added. The count of the session is not lowered: the
    /// XML of a removed rule is held until the session saves.
    ///
    /// # Errors
    ///
    /// The `Stop` of a range that holds no rule, or part of one.
    pub(super) fn remove_validations(
        &mut self,
        run: &Run<'_>,
        range: CellRange,
    ) -> Result<(), Stop> {
        let removed = self.edit.remove_data_validations(range);
        removed.map_err(|error| of_sheet(run, error))
    }
}
