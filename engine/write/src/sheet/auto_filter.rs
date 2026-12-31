//! [`AutoFilter`]: the `autoFilter` element (ECMA-376-1:2016 §18.3.1.2).

use super::{CellRange, write_attributes};
use std::io::{self, Write};

/// The filter buttons of a range: its first row holds the headers. No
/// condition is written, so the filter hides no row.
///
/// Excel keeps the range of a worksheet's filter in the defined name
/// `_xlnm._FilterDatabase` too, which
/// [`StructureEdit::set_filter_name`](crate::structure::StructureEdit::set_filter_name)
/// writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoFilter {
    range: CellRange,
}

impl AutoFilter {
    /// The filter of `range`, from the row of the headers to the last row.
    #[must_use]
    pub fn new(range: CellRange) -> Self {
        Self { range }
    }

    /// The range, from the row of the headers to the last row.
    #[must_use]
    pub fn range(self) -> CellRange {
        self.range
    }

    /// Writes `<autoFilter ref="A1:D10"/>`. `prefix` goes before the element
    /// name.
    ///
    /// # Errors
    ///
    /// The error of `out`.
    pub fn write(self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        write!(out, "<{prefix}autoFilter")?;
        write_attributes(out, &[("ref", self.range.to_string())])?;
        out.write_all(b"/>")
    }
}
