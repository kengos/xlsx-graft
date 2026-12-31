//! The `autoFilter` element of a sheet (ECMA-376-1:2016 §18.3.1.2), written
//! with its `ref` alone: the engine writes no filter condition and no sort.

use super::{CellRange, write_attributes};
use std::io::{self, Write};

/// Writes `<autoFilter ref="A1:D10"/>` for `range`, the header row and the
/// rows it filters. `prefix` goes before the element name.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_auto_filter(
    out: &mut dyn Write,
    range: CellRange,
    prefix: &str,
) -> io::Result<()> {
    write!(out, "<{prefix}autoFilter")?;
    write_attributes(out, &[("ref", range.to_string())])?;
    out.write_all(b"/>")
}
