//! Where the references, sheet prefixes and external books of a formula are,
//! each found by binary search.

use crate::{Facts, ReferenceKind, Span};

/// The spans the facts give, each list in ascending order. The spans of one
/// list do not overlap one another, and neither do those of references and
/// sheet prefixes, so a list in the order of its starts is in the order of
/// its ends too.
pub(super) struct Positions {
    references: Vec<(Span, ReferenceKind)>,
    prefixes: Vec<Span>,
    books: Vec<Span>,
}

impl Positions {
    /// The positions `facts` states.
    pub(super) fn new(facts: &Facts) -> Self {
        let mut references: Vec<(Span, ReferenceKind)> = (facts.references.iter())
            .map(|reference| (reference.span, reference.kind))
            .collect();
        let mut prefixes: Vec<Span> = facts.sheet_prefixes.iter().map(|p| p.span).collect();
        let mut books: Vec<Span> = facts.external_books.iter().map(|b| b.span).collect();
        references.sort_unstable_by_key(|(span, _)| span.start);
        prefixes.sort_unstable_by_key(|span| span.start);
        books.sort_unstable_by_key(|span| span.start);
        Self {
            references,
            prefixes,
            books,
        }
    }

    /// The kind of the reference that starts at byte `at`.
    pub(super) fn reference_starting_at(&self, at: usize) -> Option<ReferenceKind> {
        let found = (self.references).binary_search_by_key(&at, |(span, _)| span.start);
        found.ok().and_then(|i| self.references.get(i)).map(|r| r.1)
    }

    /// The kind of the reference that ends at byte `at`.
    pub(super) fn reference_ending_at(&self, at: usize) -> Option<ReferenceKind> {
        let found = (self.references).binary_search_by_key(&at, |(span, _)| span.end);
        found.ok().and_then(|i| self.references.get(i)).map(|r| r.1)
    }

    /// The sheet prefix that starts at byte `at`.
    pub(super) fn prefix_starting_at(&self, at: usize) -> Option<Span> {
        let found = self.prefixes.binary_search_by_key(&at, |span| span.start);
        found.ok().and_then(|i| self.prefixes.get(i)).copied()
    }

    /// Whether a sheet prefix ends at byte `at`.
    pub(super) fn is_prefix_end(&self, at: usize) -> bool {
        self.prefixes
            .binary_search_by_key(&at, |span| span.end)
            .is_ok()
    }

    /// Whether an external book ends at byte `at`.
    pub(super) fn is_book_end(&self, at: usize) -> bool {
        self.books
            .binary_search_by_key(&at, |span| span.end)
            .is_ok()
    }

    /// Whether `part` lies inside whole columns, whole rows or a sheet
    /// prefix.
    pub(super) fn is_in_columns_rows_or_prefix(&self, part: Span) -> bool {
        let before = (self.references).partition_point(|(span, _)| span.start <= part.start);
        let columns_or_rows = before
            .checked_sub(1)
            .and_then(|i| self.references.get(i))
            .is_some_and(|&(span, kind)| {
                matches!(kind, ReferenceKind::Columns | ReferenceKind::Rows) && part.end <= span.end
            });
        let before = (self.prefixes).partition_point(|span| span.start <= part.start);
        let prefix = before
            .checked_sub(1)
            .and_then(|i| self.prefixes.get(i))
            .is_some_and(|span| part.end <= span.end);
        columns_or_rows || prefix
    }
}
