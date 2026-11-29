//! `write_dimension`: the `dimension` element of a worksheet
//! (ECMA-376-1:2016 §18.3.1.35), written by
//! [`NewWorksheet`](super::NewWorksheet).

use std::io::{self, Write};
use xlsx_graft_cell::CellRef;

/// The `ref` of a `dimension` for the cells' top-left and bottom-right
/// corners. `None`, a worksheet with no cell, is `A1`. Corners that are one
/// cell are that cell (`B3`), as Excel writes them; other corners are a range
/// (`A1:C10`).
pub(crate) fn dimension_ref(cells: Option<(CellRef, CellRef)>) -> String {
    match cells {
        None => "A1".to_owned(),
        Some((first, last)) if first == last => first.to_string(),
        Some((first, last)) => format!("{first}:{last}"),
    }
}

/// Writes `<dimension ref="…"/>` for the cells' top-left and bottom-right
/// corners ([`dimension_ref`]), with `prefix` (the root's prefix and `:`, or
/// `""`) before the element name.
pub(crate) fn write_dimension(
    out: &mut dyn Write,
    prefix: &str,
    cells: Option<(CellRef, CellRef)>,
) -> io::Result<()> {
    let reference = dimension_ref(cells);
    write!(out, "<{prefix}dimension ref=\"{reference}\"/>")
}
