//! [`first_overlap`] and [`overlap_indices`]: two ranges that share a cell,
//! found in O((n + k) log 16,384) with two [`ColumnsTree`]s, one for the
//! ranges the sheet holds and one for the ranges given.

use super::super::CellRange;
use super::columns_tree::ColumnsTree;

/// A pair of ranges among `held` followed by `given` that share a cell, as
/// `(refused, other)`: `refused` is a range of `given` and `other` a range
/// that is in the list before it or is a range of `held`. `None` when no
/// range of `given` shares a cell with another range of `given` or with a
/// range of `held`. Two ranges of `held` are not compared.
pub(crate) fn first_overlap(
    held: &[CellRange],
    given: &[CellRange],
) -> Option<(CellRange, CellRange)> {
    let (later, earlier) = overlap_indices(held, given)?;
    let all = || held.iter().chain(given).copied();
    Some((all().nth(later)?, all().nth(earlier)?))
}

/// The positions of two ranges that share a cell, as `(later, earlier)` in
/// `held` followed by `given`; `later` is always a position of `given`, and of
/// two ranges of `given` the one later in the list. `None` when no range of
/// `given` shares a cell with another of `given` or with one of `held`; two
/// ranges of `held` are not compared. The pair is the first found from the
/// top row of the sheet down, in O((n + k) log 16,384) for the n ranges of
/// `held` and the k of `given`, and at once when `given` is empty.
///
/// The ranges are taken by top row, then left column, then position, down
/// the sheet. A range of `held` looks for a range of `given` in a tree of
/// the columns, which holds for each column the bottom row (and the
/// position) of the greatest bottom row among the ranges of `given` already
/// taken; one of `given` looks in that tree and in the one of `held`. A
/// range overlaps one taken before it when the greatest bottom row in its
/// columns is not less than the number of its top row, because the ranges
/// taken before it start at or above its top row. A range of `given` that
/// overlaps nothing is written to the tree of `given`, so no range of the
/// tree of `given` shares a cell with another, and a range of `held` is
/// written to the tree of `held` whether it overlaps a range of `held` or
/// not.
#[must_use]
pub fn overlap_indices(held: &[CellRange], given: &[CellRange]) -> Option<(usize, usize)> {
    if given.is_empty() {
        return None;
    }
    let all: Vec<CellRange> = held.iter().chain(given).copied().collect();
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&i| (all[i].first().row(), all[i].first().column(), i));
    let (mut in_held, mut in_given) = (ColumnsTree::new(), ColumnsTree::new());
    for position in order {
        let range = all[position];
        let columns = (range.first().column(), range.last().column());
        let top = range.first().row();
        let is_held = position < held.len();
        let in_given_tree = in_given.max(columns);
        let found = if is_held {
            in_given_tree
        } else {
            in_given_tree.max(in_held.max(columns))
        };
        if let Some((_, other)) = found.filter(|&(bottom, _)| bottom >= top) {
            return Some(if is_held {
                (other, position)
            } else {
                (position.max(other), position.min(other))
            });
        }
        let tree = if is_held { &mut in_held } else { &mut in_given };
        tree.raise(columns, (range.last().row(), position));
    }
    None
}
