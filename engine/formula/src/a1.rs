//! The references to cells, columns and rows of a formula as the
//! `A1-reference` of [MS-XLSX] §2.2.2, which holds no whitespace, built from
//! [`crate::Facts::references`] and [`crate::Facts::sheet_prefixes`].

use crate::token::is_space;
use crate::{Formula, ReferenceKind, Span};

/// The A1-references of a formula, from [`a1_references`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct A1References {
    /// The references written with no whitespace in them, in the order of
    /// the text.
    pub whole: Vec<A1Reference>,
    /// Where columns or rows are written with whitespace before or after the
    /// `:` (`A :C`, `1 : 3`), in the order of the text: [`crate::analyze`]
    /// reads each as one [`crate::Reference`], but such a span is not an
    /// `A1-reference`.
    pub spaced: Vec<Span>,
}

/// One `A1-reference`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct A1Reference {
    /// Which form of `A1-reference` it is.
    pub kind: A1Kind,
    /// The reference itself, without the sheet prefix before it.
    pub span: Span,
    /// The index, in [`crate::Facts::sheet_prefixes`], of the prefix whose
    /// operand starts where the reference does; `None` when no sheet prefix
    /// is written right before the reference, with only whitespace between
    /// them (`[1]!A1` has a book and no sheet prefix). In `Sheet1!A1: B2` it
    /// is `None` for `B2`, although the [`crate::Location`] of `B2` names
    /// `Sheet1`.
    pub prefix: Option<usize>,
}

/// The forms of an `A1-reference`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum A1Kind {
    /// One cell: `A1`.
    Cell,
    /// Two cells with a `:` between them: `A1:B2`.
    Area,
    /// Whole columns: `A:C`.
    Columns,
    /// Whole rows: `1:3`.
    Rows,
}

/// The A1-references of `formula`.
///
/// Two cells make one [`A1Kind::Area`] when the `:` is all the text between
/// them, so `Sheet1!A1:Sheet1!B2` and `A1 : B2` are two [`A1Kind::Cell`]s
/// each. Cells are paired from the left: a cell that is the second cell of an
/// area is not the first cell of another, so `A1:B2:C3` is the area `A1:B2`
/// and the cell `C3`.
///
/// A structured reference and a defined name are not listed, and neither is
/// an error value: `Sheet1!#REF!` gives nothing.
#[must_use]
pub fn a1_references(formula: &Formula) -> A1References {
    let mut found = A1References::default();
    let mut references = formula.facts.references.iter().peekable();
    while let Some(reference) = references.next() {
        let mut span = reference.span;
        let kind = match reference.kind {
            ReferenceKind::Table => continue,
            ReferenceKind::Cell => {
                let second = references.next_if(|next| {
                    let between = Span {
                        start: span.end,
                        end: next.span.start,
                    };
                    next.kind == ReferenceKind::Cell && formula.slice(between) == ":"
                });
                second.map_or(A1Kind::Cell, |second| {
                    span.end = second.span.end;
                    A1Kind::Area
                })
            }
            ReferenceKind::Columns => A1Kind::Columns,
            ReferenceKind::Rows => A1Kind::Rows,
        };
        // Only columns and rows can hold whitespace: a cell is one token,
        // and an area has nothing but the `:` between its cells.
        if formula.slice(span).contains(is_space) {
            found.spaced.push(span);
        } else {
            let prefix = prefix_of(formula, span.start);
            found.whole.push(A1Reference { kind, span, prefix });
        }
    }
    found
}

/// The index of the sheet prefix whose operand starts at `start`. Only the
/// last prefix that ends at or before `start` can be the prefix whose operand
/// starts at `start`: the prefixes are in the order of the text, and only
/// whitespace is between a prefix and its operand.
fn prefix_of(formula: &Formula, start: usize) -> Option<usize> {
    let prefixes = &formula.facts.sheet_prefixes;
    let index = prefixes
        .partition_point(|prefix| prefix.span.end <= start)
        .checked_sub(1)?;
    let operand = prefixes.get(index)?.operand?;
    (operand.start == start).then_some(index)
}

#[cfg(test)]
mod tests;
