//! [`Run`]: the content op being applied, as its line, its name, the cells
//! whose strings were cut to the 32,767 UTF-16 code units a cell holds,
//! whether it wrote a formula, and how many renames and deletes came before
//! it. It is given both to a sheet the session added
//! and to a sheet the workbook had.

use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Echo, Location};

/// A cell of which a string was cut to the 32,767 UTF-16 code units a cell
/// holds, as the op's place and the cell's reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cut {
    /// The place of the cell in the op as a JSON Pointer: `/rows/3/cells/2`,
    /// and empty for a `cell` op.
    pub(super) pointer: String,
    pub(super) place: CellRef,
}

/// The op being applied: its line and name, the cut cells it found, whether it
/// wrote a formula, and how many renames and deletes came before it.
pub(super) struct Run<'a> {
    pub(super) line: u64,
    pub(super) op: &'a str,
    pub(super) cuts: Vec<Cut>,
    /// The workbook is to be calculated again when it is opened: the op wrote
    /// a formula, or wrote a value (with any tag, `value: null` included) to
    /// a sheet the workbook had.
    pub(super) formulas: bool,
    /// How many renames and deletes the sheet ops before the op made: a rule
    /// the op adds follows the ones made after these.
    pub(super) changes: usize,
}

impl Run<'_> {
    /// Pushes one `CellTruncated` diagnostic for the sheet `sheet` for each
    /// cell in `cuts`, when `ok` is true (the op returned no `Stop`). An op
    /// that is refused ends the session with a failure, so the cells whose
    /// strings were cut while it was applied are not reported.
    pub(super) fn truncations(self, sheet: &str, ok: bool, diagnostics: &mut Diagnostics) {
        if !ok {
            return;
        }
        for cut in self.cuts {
            let place = cut.place.to_string();
            let location = Location::default()
                .with_line(self.line)
                .with_pointer(&cut.pointer)
                .with_place(&place);
            let truncated = Diagnostic::CellTruncated {
                sheet: Echo::new(sheet),
            };
            diagnostics.push(truncated, location);
        }
    }
}
