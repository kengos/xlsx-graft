//! [`ArrayRanges`]: which cells are inside the range of an array formula
//! read so far, in memory that does not grow with the number of the ranges
//! or their size.

use crate::sheet::CellRange;
use crate::sheet::edit::tag::attribute;
use crate::sheet::merges::ColumnsTree;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::BytesStart;

/// The ranges of the array formulas read so far, of a part whose cells are
/// given in row order (`Place::cell` returns them so).
///
/// Only a range whose top-left cell holds its formula is added, so a range
/// starts at the row of its formula, and a cell read after the formula is
/// inside it when its column is one of the range's and its row is not below
/// the last one. So the greatest last row of the ranges over each column says
/// which cells are inside one of them, and no list of the ranges is kept.
#[derive(Default)]
pub(super) struct ArrayRanges {
    /// The greatest last row of the ranges over each column; `None` before
    /// the first range.
    last_rows: Option<ColumnsTree>,
}

impl ArrayRanges {
    /// Adds the range of the formula `f` of the cell `at`, when `f` is an array
    /// formula whose `ref` reads as a range with `at` as its top-left cell.
    pub(super) fn add(&mut self, at: CellRef, f: &BytesStart<'_>) {
        let array = attribute(f, "t").is_some_and(|t| t == "array");
        let range = attribute(f, "ref")
            .filter(|_| array)
            .and_then(|text| CellRange::parse(text.trim()).ok())
            .filter(|range| range.first() == at);
        if let Some(range) = range {
            let (columns, last) = ((at.column(), range.last().column()), range.last().row());
            // The tree keeps a position with each row, which is not used here.
            (self.last_rows.get_or_insert_with(ColumnsTree::new)).raise(columns, (last, 0));
        }
    }

    /// Whether the cell `at`, read after the ranges added, is inside one.
    pub(super) fn contains(&self, at: CellRef) -> bool {
        (self.last_rows.as_ref())
            .and_then(|tree| tree.max((at.column(), at.column())))
            .is_some_and(|(last, _)| at.row() <= last)
    }
}
