//! [`overlapping`]: which of some ranges share a cell with others, found in
//! O((n + k) log 16,384) with a [`ColumnsTree`].

use super::super::CellRange;
use super::columns_tree::ColumnsTree;

/// Whether each range of `given` shares a cell with a range of `held`, in the
/// order of `given`. Two ranges of `given`, or two of `held`, are not compared.
///
/// The ranges of `given` are taken by their bottom row, down the sheet. Before
/// each, the ranges of `held` whose top row is not below its bottom row are
/// written to a tree of the columns, which holds for each column the greatest
/// bottom row among them. One of them shares a cell with the range when the
/// greatest bottom row in its columns is not above its top row.
#[must_use]
pub fn overlapping(held: &[CellRange], given: &[CellRange]) -> Vec<bool> {
    let mut found = vec![false; given.len()];
    let mut above: Vec<CellRange> = held.to_vec();
    above.sort_by_key(|range| range.first().row());
    let mut above = above.into_iter().peekable();
    let mut order: Vec<(&CellRange, &mut bool)> = given.iter().zip(&mut found).collect();
    order.sort_by_key(|(range, _)| range.last().row());
    let mut tree = ColumnsTree::new();
    for (range, found) in order {
        let (top, bottom) = (range.first().row(), range.last().row());
        while let Some(range) = above.next_if(|held| held.first().row() <= bottom) {
            tree.raise(columns(range), (range.last().row(), 0));
        }
        *found = (tree.max(columns(*range))).is_some_and(|(lowest, _)| lowest >= top);
    }
    found
}

/// The first and the last column of `range`.
fn columns(range: CellRange) -> (u16, u16) {
    (range.first().column(), range.last().column())
}
