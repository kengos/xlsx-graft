//! [`Check`]: what the save of a session verifies the workbook written
//! against.

use crate::prepare::Options;
use xlsx_graft_verify::Baseline;

/// The options the check of the save runs under, and the findings of the
/// input workbook (empty for a created workbook).
pub(in crate::write) struct Check {
    /// The options the first op's `rules` and the policy make.
    pub(in crate::write) options: Options,
    /// The findings of the input workbook, to compare the output's with.
    pub(in crate::write) baseline: Baseline,
}
