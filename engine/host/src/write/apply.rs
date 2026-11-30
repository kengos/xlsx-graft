//! [`op`]: an op after the first, other than `save`, applied to the workbook
//! the session holds.

use super::fields::OpFault;
use super::op::{self, Raw};
use super::stop::Stop;
use xlsx_graft_diagnostics::OpReason;

/// Applies the op `raw` on line `line`. The op names this position of a
/// session takes are `save` only for now: `create` and `open` are not the
/// first op, and any other name is not one the engine takes.
pub(super) fn op(raw: &Raw, line: u64) -> Result<(), Stop> {
    let invalid = |fault| Stop::in_op(line, &raw.name, fault);
    match raw.name.as_str() {
        "create" | "open" => Err(invalid(OpFault::at(OpReason::OpenNotFirst, "/op", ""))),
        _ => Err(invalid(op::unknown(raw, &["save"]))),
    }
}
