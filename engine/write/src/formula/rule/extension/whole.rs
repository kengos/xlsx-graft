//! Whether tokens of a formula are one reference and nothing else.

use xlsx_graft_formula::{A1Kind, A1References, Formula, Token};

/// The form of the reference when `tokens`, none of which is whitespace, are
/// one reference of `refs` and nothing else: its sheet prefix, when it has
/// one, and the reference. A reference with no sheet prefix takes the rule's
/// sheet name in front when a formula of the rule names a sheet, so it counts
/// too.
pub(super) fn alone(read: &Formula, refs: &A1References, tokens: &[Token]) -> Option<A1Kind> {
    let (first, last) = tokens.first().zip(tokens.last())?;
    (refs.whole.iter())
        .find(|reference| {
            let start = (reference.prefix)
                .and_then(|index| read.facts.sheet_prefixes.get(index))
                .map_or(reference.span.start, |prefix| prefix.span.start);
            reference.span.end == last.span.end && start == first.span.start
        })
        .map(|reference| reference.kind)
}
