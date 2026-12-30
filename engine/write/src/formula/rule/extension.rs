//! A formula of a rule where a formula names a sheet: the forms only such a
//! rule is refused for, the rule's sheet put in front of the references that
//! name none, and the length of the result.

pub(super) mod probe;
mod whole;

use super::tokens::{but_space, in_arguments, inside_parentheses};
use super::{RuleFormulaError, RuleUse};
use crate::formula::{FormulaError, MAX_FORMULA_UNITS};
use crate::structure::sheet_prefix;
use whole::alone;
use xlsx_graft_formula::{A1Kind, A1References, Formula, Span, Splice, TokenKind};

/// The error of the first of these checks that `read`, whose references are
/// `refs`, fails when it is used as `used`: a data validation names no LET or
/// LAMBDA parameter, columns or rows have no whitespace around their `:`,
/// each `:` outside the arguments of a function is inside one reference, a
/// list that uses cells is one reference alone, and another formula is not a
/// range alone.
pub(super) fn refuse_extension(
    read: &Formula,
    refs: &A1References,
    used: RuleUse,
) -> Result<(), RuleFormulaError> {
    let list = used == RuleUse::ListSource;
    let validation = list || used == RuleUse::ValidationFormula;
    let tokens = but_space(&read.tokens);
    let range = alone(read, refs, inside_parentheses(&tokens));
    let found = [
        (
            validation && !read.facts.params.is_empty(),
            RuleFormulaError::LambdaParameter,
        ),
        (range_operator(read, refs), RuleFormulaError::RangeOperator),
        (
            list && !refs.whole.is_empty() && alone(read, refs, &tokens).is_none(),
            RuleFormulaError::ListNotReference,
        ),
        (
            !list && range.is_some_and(|kind| kind != A1Kind::Cell),
            RuleFormulaError::OtherSheetRange,
        ),
    ];
    (found.into_iter())
        .find(|(holds, _)| *holds)
        .map_or(Ok(()), |(_, error)| Err(error))
}

/// Whether `read` writes columns or rows with whitespace around the `:`, or
/// holds a `:` outside the arguments of a function that is in none of the
/// references of `refs`.
fn range_operator(read: &Formula, refs: &A1References) -> bool {
    let in_reference =
        |at: usize| (refs.whole.iter()).any(|r| (r.span.start..r.span.end).contains(&at));
    !refs.spaced.is_empty()
        || (read.tokens.iter())
            .zip(in_arguments(&read.tokens))
            .any(|(token, inside)| {
                token.kind == TokenKind::Colon && !inside && !in_reference(token.span.start)
            })
}

/// Where a sheet name is added: an empty span at the start of each reference
/// of `refs` that has none.
fn unnamed(refs: &A1References) -> impl Iterator<Item = Span> {
    (refs.whole.iter())
        .filter(|reference| reference.prefix.is_none())
        .map(|reference| {
            let at = reference.span.start;
            Span { start: at, end: at }
        })
}

/// `read`'s text with `sheet` in front of each reference of `refs` that has
/// no sheet name. A list is also written without the whitespace around it.
pub(super) fn with_sheet(
    read: &Formula,
    refs: &A1References,
    sheet: &str,
    used: RuleUse,
) -> String {
    let prefix = format!("{}!", sheet_prefix(sheet, None));
    let tokens = but_space(&read.tokens);
    let ends = (tokens.first().zip(tokens.last())).filter(|_| used == RuleUse::ListSource);
    let before = ends.map(|(first, _)| Span {
        start: 0,
        end: first.span.start,
    });
    let after = ends.map(|(_, last)| Span {
        start: last.span.end,
        end: read.text.len(),
    });
    let named = unnamed(refs).map(|span| (span, prefix.as_str()));
    let mut splice = Splice::new(&read.text);
    (before.map(|span| (span, "")).into_iter())
        .chain(named)
        .chain(after.map(|span| (span, "")))
        .for_each(|(span, with)| {
            splice.replace(span, with);
        });
    splice.finish()
}

/// An error when `text` is longer than a formula may be.
pub(super) fn refuse_length(text: &str) -> Result<(), RuleFormulaError> {
    let units = text.encode_utf16().count();
    (units <= MAX_FORMULA_UNITS)
        .then_some(())
        .ok_or(RuleFormulaError::Formula(FormulaError::TooLong { units }))
}
