//! [`Stop`]: why a session ends before it writes a workbook, and the
//! [`WriteReport`] each is.

use super::fields::OpFault;
use super::lines::LineFault;
use super::report::WriteReport;
use super::session::{Done, Session};
use crate::failure::Failure;
use crate::report::{FailOn, Report};
use std::io;
use xlsx_graft_diagnostics::{
    Diagnostic, Echo, Location, OpReason, OpRefusal, OptionalNumber, Record, RowArgs,
};
use xlsx_graft_write::WriteError;

/// An op the engine refuses for what the workbook holds.
#[derive(Debug)]
pub(super) struct Refused {
    /// The line's number.
    pub(super) line: u64,
    /// The name of the op, as the line writes it.
    pub(super) op: String,
    /// The place in the op that is refused, as a JSON Pointer.
    pub(super) pointer: String,
    /// Why the workbook refuses it.
    pub(super) reason: OpRefusal,
    /// The value of the workbook that decided it.
    pub(super) hint: String,
    /// The numbers the reason has besides.
    pub(super) extra: Extra,
}

/// The first thing that ended a session.
#[derive(Debug)]
pub(super) enum Stop {
    /// The op on line `line` is not valid.
    Invalid {
        /// The line's number, counted from 1.
        line: u64,
        /// The name the line writes for its op; empty when the line has no
        /// `op` that is a string.
        op: String,
        /// What is wrong with it.
        fault: OpFault,
    },
    /// The engine refuses the op for what the workbook holds.
    Refused(Box<Refused>),
    /// The rules of the first op are not valid: the faults, each with the
    /// line and the place of the rules in the op, and how strict the result
    /// is.
    Rules {
        /// The `rules_invalid` and `target_invalid` records.
        records: Vec<Record>,
        /// The stricter `failOn` the policy and the rules say.
        fail_on: FailOn,
    },
    /// The engine failed to read or write, for a reason that is not in the
    /// ops or the workbook (an I/O error of the ops, the input or the output).
    Failed(Failure),
    /// The findings of the input workbook could not be computed: the report
    /// `baseline_path` or `baseline_bytes` gives, used as the session's result.
    Baseline(Box<Report>),
    /// The input package could not be opened because of what it holds; the
    /// diagnostics already pushed say why.
    Closed,
}

/// The numbers an `op_refused` may carry besides its reason, each when the
/// reason has one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Extra {
    /// The largest value the op may give; for `style_items_too_many`, the
    /// most items the list of the styles part that the hint names may have.
    pub(super) max: Option<u64>,
    /// The row number the op gave, which is not after `last_row`, or the row
    /// the op writes to that is not above the first row the `appendRows` ops
    /// wrote.
    pub(super) row: Option<u64>,
    /// The last row written to the sheet or, for the first row of an
    /// `appendRows` op, the last row of the sheet, with the rows an earlier
    /// `appendRows` op gave.
    pub(super) last_row: Option<u64>,
    /// The column of the last cell written in the last row.
    pub(super) last_column: Option<u64>,
    /// The first row the `appendRows` ops wrote to the sheet.
    pub(super) first_row: Option<u64>,
}

impl Stop {
    /// The refusal `reason` of the op named `op` on line `line`, at
    /// `pointer` of the op, with the workbook's value `hint`.
    pub(super) fn refused(
        line: u64,
        op: &str,
        pointer: &str,
        reason: OpRefusal,
        hint: &str,
    ) -> Self {
        Self::refused_with(line, op, pointer, reason, hint, Extra::default())
    }

    /// As [`refused`](Self::refused), with the numbers `extra` says.
    pub(super) fn refused_with(
        line: u64,
        op: &str,
        pointer: &str,
        reason: OpRefusal,
        hint: &str,
        extra: Extra,
    ) -> Self {
        Self::Refused(Box::new(Refused {
            line,
            op: op.to_owned(),
            pointer: pointer.to_owned(),
            reason,
            hint: hint.to_owned(),
            extra,
        }))
    }

    /// The fault `fault` of the line `line`, which has no readable name of
    /// an op.
    pub(super) fn at(line: u64, fault: OpFault) -> Self {
        Self::in_op(line, "", fault)
    }

    /// The fault `fault` of the op named `op` on line `line`.
    pub(super) fn in_op(line: u64, op: &str, fault: OpFault) -> Self {
        Self::Invalid {
            line,
            op: op.to_owned(),
            fault,
        }
    }

    /// [`Stop::Baseline`] of `report`.
    pub(super) fn baseline(report: Report) -> Self {
        Self::Baseline(Box::new(report))
    }

    /// An `io` failure saying `message`, with no `detail`. The message quotes
    /// nothing that has to be kept short: numbers, ranges of cells, fixed
    /// words, or a text of the workbook already cut to an `Echo`.
    pub(super) fn io(message: String) -> Self {
        Self::Failed(Failure::io(message))
    }

    /// The failure of a session that holds `what` to add to a sheet and has not
    /// opened the structure of the workbook, which the op that gives it does: a
    /// mistake of the engine.
    pub(super) fn unopened(what: &str) -> Self {
        Self::io(format!(
            "{what} cannot be added: no op opened the structure of the workbook"
        ))
    }

    /// An `io` failure that says the sentence `say` makes of `error`, as
    /// [`Failure::io_error`] does.
    pub(super) fn io_error(error: &io::Error, say: impl Fn(io::Error) -> String) -> Self {
        Self::Failed(Failure::io_error(error, say))
    }
}

impl From<LineFault> for Stop {
    fn from(fault: LineFault) -> Self {
        match fault {
            LineFault::TooLong { number, max } => {
                Self::at(number, OpFault::bare(OpReason::TooLarge, &max.to_string()))
            }
            LineFault::Io(error) => Self::io_error(&error, |error| {
                format!("the ops could not be read: {error}")
            }),
        }
    }
}

impl From<WriteError> for Stop {
    fn from(error: WriteError) -> Self {
        Self::Failed(Failure::of_write(error))
    }
}

impl Session<'_> {
    /// The end of the session at `stop`: no workbook is written.
    pub(super) fn stopped(mut self, stop: Stop) -> Done {
        let mut error = None;
        match stop {
            Stop::Invalid { line, op, fault } => {
                let location = Location::default().with_line(line);
                let location = match fault.pointer.as_deref() {
                    Some(pointer) => location.with_pointer(pointer),
                    None => location,
                };
                let diagnostic = Diagnostic::OpInvalid {
                    reason: fault.reason,
                    op: Echo::new(&op),
                    hint: Echo::new(&fault.hint),
                    max: OptionalNumber(fault.max),
                };
                self.diagnostics.push_kept(diagnostic, location);
            }
            Stop::Refused(refused) => {
                let Refused {
                    line,
                    op,
                    pointer,
                    reason,
                    hint,
                    extra,
                } = *refused;
                let location = Location::default().with_line(line).with_pointer(&pointer);
                let diagnostic = Diagnostic::OpRefused {
                    reason,
                    op: Echo::new(&op),
                    hint: Echo::new(&hint),
                    max: OptionalNumber(extra.max),
                    rows: Box::new(RowArgs {
                        row: OptionalNumber(extra.row),
                        last_row: OptionalNumber(extra.last_row),
                        last_column: OptionalNumber(extra.last_column),
                        first_row: OptionalNumber(extra.first_row),
                    }),
                };
                self.diagnostics.push_kept(diagnostic, location);
            }
            Stop::Rules { records, fail_on } => {
                return Done {
                    report: WriteReport::refused(records, fail_on),
                    bytes: None,
                };
            }
            Stop::Baseline(report) => {
                return Done {
                    report: WriteReport::from_report(*report),
                    bytes: None,
                };
            }
            Stop::Failed(failure) => error = Some(failure),
            // `Stop::Closed` is returned only after the diagnostics that say
            // why the session ended were pushed, so this arm pushes no diagnostic.
            Stop::Closed => {}
        }
        let report = WriteReport::finished(self.diagnostics, self.fail_on, error, false);
        Done {
            report,
            bytes: None,
        }
    }
}

#[cfg(test)]
mod tests;
