//! [`Stop`]: why a session ends before it writes a workbook, and the
//! [`WriteReport`] each is.

use super::fields::OpFault;
use super::lines::LineFault;
use super::report::WriteReport;
use super::session::{Done, Session};
use crate::report::{FailOn, Failure};
use xlsx_graft_diagnostics::{Diagnostic, Echo, Location, OpReason, OpRefusal, Record};
use xlsx_graft_write::WriteError;

/// The first thing that ended a session.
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
    /// The engine refuses the op on line `line` for what the workbook holds.
    Refused {
        /// The line's number.
        line: u64,
        /// The name of the op, as the line writes it.
        op: String,
        /// The place in the op that is refused, as a JSON Pointer; `None`
        /// when the refusal is about no place in it.
        pointer: Option<String>,
        /// Why the workbook refuses it.
        reason: OpRefusal,
        /// The value of the workbook that decided it.
        hint: String,
    },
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
    /// The input package could not be opened because of what it holds; the
    /// diagnostics already pushed say why.
    Closed,
}

impl Stop {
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

    /// An `io` failure saying `message`.
    pub(super) fn io(message: String) -> Self {
        Self::Failed(Failure::io(message))
    }
}

impl From<LineFault> for Stop {
    fn from(fault: LineFault) -> Self {
        match fault {
            LineFault::TooLong { number, max } => {
                Self::at(number, OpFault::bare(OpReason::TooLarge, &max.to_string()))
            }
            LineFault::Io(error) => Self::io(format!("the ops could not be read: {error}")),
        }
    }
}

impl From<WriteError> for Stop {
    fn from(error: WriteError) -> Self {
        Self::io(error.to_string())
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
                };
                self.diagnostics.push_kept(diagnostic, location);
            }
            Stop::Refused {
                line,
                op,
                pointer,
                reason,
                hint,
            } => {
                let location = Location::default().with_line(line);
                let location = match pointer.as_deref() {
                    Some(pointer) => location.with_pointer(pointer),
                    None => location,
                };
                let diagnostic = Diagnostic::OpRefused {
                    reason,
                    op: Echo::new(&op),
                    hint: Echo::new(&hint),
                };
                self.diagnostics.push_kept(diagnostic, location);
            }
            Stop::Rules { records, fail_on } => {
                return Done {
                    report: WriteReport::refused(records, fail_on),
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
