//! Whether tokens of a formula are one reference with a sheet name and
//! nothing else.

use xlsx_graft_formula::{A1Kind, A1References, Formula, Token};

/// The form of the reference when `tokens`, none of which is whitespace, are
/// a sheet prefix of `read` and the reference of `refs` it is in front of,
/// and nothing else.
pub(super) fn alone(read: &Formula, refs: &A1References, tokens: &[Token]) -> Option<A1Kind> {
    let (first, last) = tokens.first().zip(tokens.last())?;
    (refs.whole.iter())
        .find(|reference| {
            reference.span.end == last.span.end
                && (reference.prefix)
                    .and_then(|index| read.facts.sheet_prefixes.get(index))
                    .is_some_and(|prefix| prefix.span.start == first.span.start)
        })
        .map(|reference| reference.kind)
}
