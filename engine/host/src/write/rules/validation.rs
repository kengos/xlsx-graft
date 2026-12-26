//! [`HeldValidations`]: the data validations the ops of a session added to a
//! sheet, and the ranges its `removeDataValidation` ops name. A sheet holds
//! them until the session saves and writes none of them yet.

use crate::write::content_op::ValidationOp;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_write::sheet::CellRange;

/// What the data validation ops of a session did to one sheet.
#[derive(Default)]
pub(in crate::write) struct HeldValidations {
    validations: Vec<ValidationOp>,
}

impl HeldValidations {
    /// Holds the data validation `rule` of the op `run`. `totals` counts the
    /// data validations the session holds in all.
    ///
    /// # Errors
    ///
    /// `data_validations_too_many` when the session holds the most already.
    pub(in crate::write) fn add(
        &mut self,
        run: &Run<'_>,
        rule: ValidationOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_validation(run)?;
        self.validations.push(rule);
        Ok(())
    }

    /// Does nothing: a sheet writes none of the data validations it holds, so
    /// there is none to remove inside `range` yet.
    pub(in crate::write) fn remove(&mut self, _range: CellRange) {}

    /// The number of data validations the sheet holds, for
    /// [`Totals::remove`](crate::write::totals::Totals::remove).
    pub(in crate::write) fn count(&self) -> usize {
        self.validations.len()
    }
}
