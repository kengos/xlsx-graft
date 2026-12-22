//! [`HeldRules`]: the data validations and the conditional format rules the
//! ops of a session added to a sheet, and the ranges its remove ops name. A
//! sheet holds them until the session saves and writes none of them yet: the
//! worksheet a session saves is the one it would save without these ops.

use super::content_op::{FormatOp, ValidationOp};
use super::op_run::Run;
use super::stop::Stop;
use super::totals::Totals;
use xlsx_graft_write::sheet::CellRange;

/// What the rule ops of a session did to one sheet.
#[derive(Default)]
pub(super) struct HeldRules {
    validations: Vec<ValidationOp>,
    formats: Vec<FormatOp>,
}

impl HeldRules {
    /// Holds the data validation `rule` of the op `run`. `totals` counts the
    /// data validations the session holds in all.
    ///
    /// # Errors
    ///
    /// `data_validations_too_many` when the session holds the most already.
    pub(super) fn add_validation(
        &mut self,
        run: &Run<'_>,
        rule: ValidationOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_validation(run)?;
        self.validations.push(rule);
        Ok(())
    }

    /// Holds the conditional format rule `rule` of the op `run`. `totals`
    /// counts the rules the session holds in all.
    ///
    /// # Errors
    ///
    /// `conditional_formats_too_many` when the session holds the most already.
    pub(super) fn add_format(
        &mut self,
        run: &Run<'_>,
        rule: FormatOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_format(run)?;
        self.formats.push(rule);
        Ok(())
    }

    /// Does nothing: a sheet writes none of the data validations it holds, so
    /// there is none to remove inside `range` yet.
    pub(super) fn remove_validations(&mut self, _range: CellRange) {}

    /// Does nothing: a sheet writes none of the conditional format rules it
    /// holds, so there is none to remove inside `range` yet.
    pub(super) fn remove_formats(&mut self, _range: CellRange) {}

    /// The number of data validations the sheet holds, for
    /// [`Totals::remove`](super::totals::Totals::remove).
    pub(super) fn validation_count(&self) -> usize {
        self.validations.len()
    }

    /// The number of conditional format rules the sheet holds.
    pub(super) fn format_count(&self) -> usize {
        self.formats.len()
    }
}

#[cfg(test)]
pub(in crate::write) mod tests;
