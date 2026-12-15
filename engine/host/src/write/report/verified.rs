//! [`WriteReport::verified`]: the result of a session whose workbook written
//! was verified against the input's findings.

use super::{WriteReport, reaches_fail_on};
use crate::report::{Counts, FailOn, Failure};
use crate::save::Saved;
use xlsx_graft_diagnostics::Diagnostics;

impl WriteReport {
    /// The result of a session that gave `diagnostics` and `error`, and
    /// `saved` when its workbook written was verified (`None` otherwise).
    /// The result's `diagnostics` list the session's findings, then those the
    /// write introduced, and its `counts` count all of them; `ok` is described
    /// at [`WriteReport::ok`].
    pub(in crate::write) fn verified(
        diagnostics: Diagnostics,
        fail_on: FailOn,
        error: Option<Failure>,
        saved: Option<Saved>,
    ) -> Self {
        let Some(saved) = saved else {
            return Self::finished(diagnostics, fail_on, error, false);
        };
        let reached = reaches_fail_on(&diagnostics, fail_on);
        let mut listed = diagnostics.finish();
        listed.extend(saved.introduced);
        Self {
            ok: !reached && error.is_none() && saved.ok,
            fail_on,
            counts: Counts::tally(&listed),
            carried_counts: saved.carried_counts,
            error,
            diagnostics: listed,
            carried_diagnostics: saved.carried,
            styles_part: None,
            sheets: Vec::new(),
        }
    }
}
