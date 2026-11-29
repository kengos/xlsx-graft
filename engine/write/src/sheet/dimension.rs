//! `write_dimension`: the `dimension` element of a worksheet
//! (ECMA-376-1:2016 §18.3.1.35), written by
//! [`NewWorksheet`](super::NewWorksheet).

use std::io::{self, Write};
use xlsx_graft_cell::CellRef;

/// Writes `<dimension ref="…"/>` for the cells' top-left and bottom-right
/// corners, with `prefix` (the root's prefix and `:`, or `""`) before the
/// element name. `None`, a worksheet with no cell, is written as `A1`.
/// Corners that are one cell are written as that cell (`B3`), as Excel
/// writes them; other corners are written as a range (`A1:C10`).
pub(crate) fn write_dimension(
    out: &mut dyn Write,
    prefix: &str,
    cells: Option<(CellRef, CellRef)>,
) -> io::Result<()> {
    let reference = match cells {
        None => "A1".to_owned(),
        Some((first, last)) if first == last => first.to_string(),
        Some((first, last)) => format!("{first}:{last}"),
    };
    write!(out, "<{prefix}dimension ref=\"{reference}\"/>")
}
