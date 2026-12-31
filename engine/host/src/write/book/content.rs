//! The ops that write the content of a sheet, as the [`Book`] applies them:
//! the sheet is looked up by its name, and the op is applied to the sheet the
//! session added (once the ops such a sheet does not take are refused, and
//! with the style names of the op resolved) or to the sheet the workbook had.
//! The cells whose strings were cut are then reported. The defined name of an
//! `autoFilter` op is set, and the name of the table of an `addTable` op is
//! taken, when the op is applied, so that the ops after it see the name, and
//! change it, as they do every other.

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

/// What a content op changes among the names of the workbook.
enum Named {
    /// The defined name of the auto filter of the sheet: the range of an
    /// `autoFilter` op.
    Filter(Option<CellRange>),
    /// The name of the table an `addTable` op adds.
    Table(String),
}

impl Named {
    /// What `op` changes; `None` for an op that changes no name.
    fn of(op: &ContentOp) -> Option<Self> {
        match op {
            ContentOp::AutoFilter(range) => Some(Self::Filter(*range)),
            ContentOp::AddTable(table) => Some(Self::Table(table.name.clone())),
            _ => None,
        }
    }
}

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
        let named = Named::of(&op);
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
        let outcome = outcome.and_then(|()| {
            let edit = self.edit(limits, diagnostics)?;
            match named {
                Some(Named::Filter(range)) => edit
                    .set_auto_filter(&sheet, range)
                    .map_err(|error| refusal::of_filter(&error, line, name)),
                Some(Named::Table(table)) => edit
                    .add_table_name(&sheet, &table)
                    .map_err(|error| refusal::of_table(&error, line, name)),
                None => Ok(()),
            }
        });
        let formulas = run.formulas;
        run.truncations(&sheet, outcome.is_ok(), diagnostics);
        if formulas && outcome.is_ok() {
            self.recalculate();
        }
        outcome
    }
}
