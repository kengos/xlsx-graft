//! [`WriteReport`]: the result of a write session, and the JSON every host
//! prints it as.
//!
//! ```json
//! {
//!   "ok": false,
//!   "failOn": "error",
//!   "counts": { "error": 1, "warn": 0, "notice": 0 },
//!   "carriedCounts": { "error": 0, "warn": 0, "notice": 0 },
//!   "error": null,
//!   "diagnostics": [ { "code": "op_invalid", "severity": "error" } ],
//!   "carriedDiagnostics": [],
//!   "sheets": [ { "name": "Data" } ]
//! }
//! ```
//!
//! The keys of a [`Report`](crate::Report), then `carriedDiagnostics`: the
//! diagnostics of problems that were in the input workbook and are written
//! unchanged into the output. A problem the session's own ops cause is in
//! `diagnostics`. For now `diagnostics` holds every finding of the session,
//! and `carriedDiagnostics` is empty. A session writes no workbook when its
//! result is not `ok`.
//!
//! `sheets` lists the sheets of the workbook written, in their order and
//! hidden ones included, each as an object with its `name`. It is empty when
//! the result is not `ok`, and when the workbook part of an opened workbook
//! cannot be read and no sheet op was given.

use crate::report::{Counts, FailOn, Failure};
use serde::Serialize;
use xlsx_graft_diagnostics::{Diagnostics, Record};

/// The result of a write session.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteReport {
    /// A workbook was written, no diagnostic is as strong as `fail_on` (an
    /// error always is) and `error` is `None`.
    pub ok: bool,
    /// How strict this result is: the stricter of the policy and the rules.
    pub fail_on: FailOn,
    /// How many of each severity `diagnostics` lists.
    pub counts: Counts,
    /// How many of each severity `carried_diagnostics` lists.
    pub carried_counts: Counts,
    /// Why the engine could not read the input or write the output, when it
    /// could not.
    pub error: Option<Failure>,
    /// Every problem found, in the order found.
    pub diagnostics: Vec<Record>,
    /// The diagnostics of problems that were in the input workbook and are
    /// written unchanged into the output.
    pub carried_diagnostics: Vec<Record>,
    /// The sheets of the workbook written, in their order.
    pub sheets: Vec<SheetEntry>,
}

/// A sheet of the workbook a session wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SheetEntry {
    /// The sheet's name.
    pub name: String,
}

impl WriteReport {
    /// The result of a session that gave `diagnostics`, stopped by `error`
    /// when it was, and wrote a workbook when `wrote`.
    pub(super) fn finished(
        diagnostics: Diagnostics,
        fail_on: FailOn,
        error: Option<Failure>,
        wrote: bool,
    ) -> Self {
        let failed = reaches_fail_on(&diagnostics, fail_on) || error.is_some() || !wrote;
        Self::of(!failed, fail_on, error, diagnostics.finish())
    }

    /// The result of a session whose rules were not valid: never `ok`.
    pub(super) fn refused(diagnostics: Vec<Record>, fail_on: FailOn) -> Self {
        Self::of(false, fail_on, None, diagnostics)
    }

    fn of(ok: bool, fail_on: FailOn, error: Option<Failure>, diagnostics: Vec<Record>) -> Self {
        Self {
            ok,
            fail_on,
            counts: Counts::tally(&diagnostics),
            carried_counts: Counts::default(),
            error,
            diagnostics,
            carried_diagnostics: Vec::new(),
            sheets: Vec::new(),
        }
    }

    /// The result with the `names` of the sheets of the workbook written as
    /// its `sheets`, when it is `ok`; a result that is not `ok` lists none.
    pub(super) fn named(mut self, names: Vec<String>) -> Self {
        if self.ok {
            self.sheets = names.into_iter().map(|name| SheetEntry { name }).collect();
        }
        self
    }

    /// The result as the JSON every host prints, in one line.
    ///
    /// # Errors
    ///
    /// Never in practice: every field serializes. `serde_json`'s own error
    /// is returned rather than hidden.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }
}

/// Whether `diagnostics` hold a finding as strong as `fail_on` says fails a
/// session: an error, or a warning when `fail_on` is `warn`. A session whose
/// diagnostics meet it is not `ok`, and writes no workbook.
pub(super) fn reaches_fail_on(diagnostics: &Diagnostics, fail_on: FailOn) -> bool {
    diagnostics.has_errors() || (fail_on == FailOn::Warn && diagnostics.has_warnings())
}

#[cfg(test)]
mod tests;
