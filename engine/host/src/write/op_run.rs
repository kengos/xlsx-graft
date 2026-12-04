//! [`Run`]: the op being applied, as its line and name and the cells of it
//! that were cut, which the ops that write a sheet's content share.

use xlsx_graft_cell::CellRef;

/// A cell of which a string was cut to the 32,767 UTF-16 code units a cell
/// holds, as the op's place and the cell's reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cut {
    /// The place of the cell in the op as a JSON Pointer: `/rows/3/cells/2`,
    /// and empty for a `cell` op.
    pub(super) pointer: String,
    pub(super) place: CellRef,
}

/// The op being applied: its line and name, and the cut cells it found.
pub(super) struct Run<'a> {
    pub(super) line: u64,
    pub(super) op: &'a str,
    pub(super) cuts: Vec<Cut>,
}
