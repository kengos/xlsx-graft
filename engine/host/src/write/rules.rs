//! [`HeldFormats`]: the conditional format rules the ops of a session added
//! to a sheet. A sheet holds them until the session saves and writes none of
//! them yet: the worksheet a session saves is the one it would save without
//! the conditional format ops. A `removeConditionalFormat` op holds and
//! removes nothing. `validation.rs` makes the engine's `DataValidation` from a
//! `dataValidation` op.

mod validation;

use super::content_op::FormatOp;
use super::op_run::Run;
use super::stop::Stop;
use super::totals::Totals;
use xlsx_graft_write::sheet::CellRange;

pub(super) use validation::{of_sheet, of_write, prepared};

/// What the conditional format ops of a session did to one sheet.
#[derive(Default)]
pub(super) struct HeldFormats {
    formats: Vec<FormatOp>,
}

impl HeldFormats {
    /// Holds the conditional format rule `rule` of the op `run`. `totals`
    /// counts the rules the session holds in all.
    ///
    /// # Errors
    ///
    /// `conditional_formats_too_many` when the session holds the most already.
    pub(super) fn add(
        &mut self,
        run: &Run<'_>,
        rule: FormatOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_format(run)?;
        self.formats.push(rule);
        Ok(())
    }

    /// Does nothing: a sheet writes none of the conditional format rules it
    /// holds, so there is none to remove inside `range` yet.
    pub(super) fn remove(&mut self, _range: CellRange) {}

    /// The number of conditional format rules the sheet holds.
    pub(super) fn count(&self) -> usize {
        self.formats.len()
    }
}

#[cfg(test)]
pub(in crate::write) mod tests;
