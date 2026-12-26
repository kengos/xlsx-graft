//! The forms no rule formula takes, whether it names a sheet or not.

use super::RuleFormulaError;
use super::tokens::in_arguments;
use std::collections::{BTreeSet, HashMap, HashSet};
use xlsx_graft_formula::{A1References, Formula, ReferenceKind, TokenKind};

/// An error for the first of these forms `read` holds: another workbook, a
/// range of sheets, a structured reference, an array constant, the union
/// operator, the intersection operator, or a `!` that ends no sheet name,
/// has whitespace directly before it, or is not followed directly by a
/// reference, a name or `#REF!`, a call right after a sheet name being taken
/// only when its `(` is closed (`stray_bang`). `refs` are the references of `read`.
pub(super) fn refuse_forms(read: &Formula, refs: &A1References) -> Result<(), RuleFormulaError> {
    let facts = &read.facts;
    let other_workbook = !facts.external_books.is_empty()
        || !facts.dde_links.is_empty()
        || facts.sheet_prefixes.iter().any(|p| p.book.is_some());
    let three_d = facts.sheet_prefixes.iter().any(|p| p.last.is_some());
    let structured = (facts.references.iter()).any(|r| r.kind == ReferenceKind::Table);
    let array = (read.tokens.iter()).any(|t| t.kind == TokenKind::OpenBrace);
    let found = [
        (other_workbook, RuleFormulaError::OtherWorkbook),
        (three_d, RuleFormulaError::ThreeDReference),
        (structured, RuleFormulaError::StructuredReference),
        (array, RuleFormulaError::ArrayConstant),
        (union(read), RuleFormulaError::UnionOperator),
        (intersection(read), RuleFormulaError::IntersectionOperator),
        (stray_bang(read, refs), RuleFormulaError::StrayBang),
    ];
    (found.into_iter())
        .find(|(holds, _)| *holds)
        .map_or(Ok(()), |(_, error)| Err(error))
}

/// Whether a `,` of `read` separates no arguments of a function.
fn union(read: &Formula) -> bool {
    (read.tokens.iter())
        .zip(in_arguments(&read.tokens))
        .any(|(token, inside)| token.kind == TokenKind::Comma && !inside)
}

/// Whether whitespace of `read` is between the end of a value and the start
/// of another. The postfix `%` ends a value.
fn intersection(read: &Formula) -> bool {
    use TokenKind::{
        Bracket, CloseParen, ErrorValue, Number, OpenParen, Operator, SheetName, String,
        Whitespace, Word,
    };
    read.tokens.windows(3).any(|around| {
        matches!(
            around,
            [before, space, after]
                if space.kind == Whitespace
                    && (matches!(
                        before.kind,
                        Word | Number | String | Bracket | ErrorValue | CloseParen
                    ) || (before.kind == Operator && read.slice(before.span) == "%"))
                    && matches!(
                        after.kind,
                        Word | Number | String | SheetName | Bracket | ErrorValue | OpenParen
                    )
        )
    })
}

/// Whether a `!` of `read` fails to end a sheet prefix with no whitespace
/// between the sheet name and the `!`, or is not followed directly by what
/// such a prefix takes ([MS-XLSX] §2.2.2: a reference, `#REF!`, or a name,
/// called or not).
///
/// A sheet prefix that qualifies no operand
/// ([`SheetPrefix::operand`](xlsx_graft_formula::SheetPrefix::operand) is
/// `None`) fails too: a call right after the sheet name whose `(` is never
/// closed (`Sheet1!SUM(A1`), and a name with a function prefix and no `(`
/// after it (`Sheet1!_xlfn.X`). A delete could not rewrite such a sheet name. No other
/// unclosed parenthesis is refused here (`SUM(Sheet1!A1` passes).
///
/// Columns or rows written with whitespace around the `:` (`Sheet1!A :C`) are
/// not refused here: `range_operator` refuses them.
fn stray_bang(read: &Formula, refs: &A1References) -> bool {
    let facts = &read.facts;
    // Where each sheet prefix that qualifies an operand starts, by where it
    // ends.
    let prefixes: HashMap<usize, usize> = (facts.sheet_prefixes.iter())
        .filter(|prefix| prefix.operand.is_some())
        .map(|prefix| (prefix.span.end, prefix.span.start))
        .collect();
    let spaces: BTreeSet<usize> = (read.tokens.iter())
        .filter(|token| token.kind == TokenKind::Whitespace)
        .map(|token| token.span.start)
        .collect();
    let error_refs = (read.tokens.iter()).filter(|token| {
        token.kind == TokenKind::ErrorValue && read.slice(token.span).eq_ignore_ascii_case("#REF!")
    });
    // Where each thing a sheet prefix takes starts.
    let operands: HashSet<usize> = (refs.whole.iter().map(|reference| reference.span))
        .chain(refs.spaced.iter().copied())
        .chain(facts.names.iter().map(|name| name.span))
        .chain(facts.calls.iter().map(|call| call.span))
        .chain(error_refs.map(|token| token.span))
        .map(|span| span.start)
        .collect();
    (read.tokens.iter())
        .filter(|token| token.kind == TokenKind::Bang)
        .any(|bang| {
            let end = bang.span.end;
            let unspaced = prefixes
                .get(&end)
                .is_some_and(|&start| spaces.range(start..end).next().is_none());
            !(unspaced && operands.contains(&end))
        })
}
