//! The data validations of an [`AddedSheet`](super::AddedSheet): each rule is
//! made into its XML as its op is read, by the writer that the first op makes.

use crate::write::content_op::ValidationOp;
use crate::write::op_run::Run;
use crate::write::row_stream::Maker;
use crate::write::rules::{of_write, prepared};
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_write::sheet::{DataValidations, DataValidationsWriter};
use xlsx_graft_write::structure::SheetChanges;

/// The data validations the ops gave one sheet.
#[derive(Default)]
pub(super) struct Validations<'s> {
    writer: Option<DataValidationsWriter<'s>>,
    /// How many rules were added.
    added: usize,
}

impl<'s> Validations<'s> {
    /// Adds the rule of the op `run` to the sheet `sheet`; `maker` makes the
    /// writer, and `totals` counts the data validations of the session.
    ///
    /// # Errors
    ///
    /// The first of these that applies: the `Stop` of a rule the engine cannot
    /// write; `data_validations_too_many` when the session holds the most
    /// already; the `Stop` of a rule the sheet refuses.
    pub(super) fn add(
        &mut self,
        run: &Run<'_>,
        op: &ValidationOp,
        (sheet, maker): (&str, &Maker<'s>),
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let rule = prepared(run, op, sheet, maker.system())?;
        totals.add_validation(run)?;
        let writer = self.writer.get_or_insert_with(|| maker.validations());
        writer.push(&rule).map_err(|error| of_write(run, error))?;
        self.added += 1;
        Ok(())
    }

    /// The number of rules added, for
    /// [`Totals::remove`](crate::write::totals::Totals::remove).
    pub(super) fn count(&self) -> usize {
        self.added
    }

    /// The rules to write, when an op gave one, their formulas to be written
    /// with the renames and deletes of `changes` that came after each rule.
    pub(super) fn finish(self, changes: Option<&SheetChanges>) -> Option<DataValidations> {
        let mut rules = self.writer.map(DataValidationsWriter::finish);
        rules
            .iter_mut()
            .zip(changes)
            .for_each(|(rules, changes)| rules.follow_sheet_changes(changes.clone()));
        rules
    }
}
