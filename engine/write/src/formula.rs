//! [`prepare`]: a formula as the caller writes it, made into the text a
//! workbook stores, or refused.
//!
//! # The input
//!
//! The formula as a workbook saves it: English function names, `,` between
//! arguments, **no leading `=`**, and its `_xHHHH_` escapes already undone
//! (the text of the formula itself, in which `_x0041_` stands for those
//! characters and not for `A`). A text that holds an escape written with an
//! upper-case `X` (`_X0041_`) is refused as malformed, in a string too. The
//! cell writer escapes only `_x` (lower case), so `_X0041_` is stored as
//! written; ECMA-376 does not say whether `_XHHHH_` is an escape, and Excel
//! may read it as `A`.
//!
//! # The output
//!
//! [`Prepared::text`] is in the same form, undone: the cell writer makes the
//! `_xHHHH_` escapes when it writes it. Nothing but the places below
//! changes, so a formula with no function of the table and no LET or LAMBDA
//! is returned unchanged, byte for byte.
//!
//! # What it promises
//!
//! 1. **Prefixes**: a call of a function the table of
//!    [`xlsx_graft_compat`] has a prefix for (`NAME(`, with no sheet in
//!    front, whitespace between the name and `(` allowed, and not passed as a
//!    value) has the written `_xlfn.` and `_xlws.` taken off and the table's
//!    put back; the name stays as written (`xlookup(` is `_xlfn.xlookup(`).
//!    A formula written with `prepare` and read with `analyze` states the
//!    same call names, each with the table's prefix.
//! 2. **No prefix to write**: a call of a function whose prefix the table
//!    does not say (ENCODEURL, CALL, COPILOT, REGISTER.ID) is
//!    [`FormulaError::PrefixUnknown`].
//! 3. **Left as written**: a name the table lacks, a word with `_xludf.`,
//!    `_xleta.` or any prefix other than none, `_xlfn.`, `_xlws.` and
//!    `_xlfn._xlws.` (letter case aside), a call with a sheet in front, and a
//!    function passed as a value.
//! 4. **LET and LAMBDA**: `_xlpm.` is put before each parameter's name and
//!    the words in its scope that name it
//!    (`xlsx_graft_formula::unprefixed_params`), and such a call (`f(2)`)
//!    is not looked up in the table. A word that has `_xlpm.` is kept.
//! 5. **Operators**: `#` after a reference (`A1#`) is
//!    [`FormulaError::SpillOperator`] and `@` is
//!    [`FormulaError::ImplicitIntersection`]; neither is converted. Write
//!    `ANCHORARRAY(A1)` and `SINGLE(...)`. `T[@a]` is a structured reference
//!    and is kept.
//! 6. **Not a formula**: a leading `=` is [`FormulaError::LeadingEquals`],
//!    and a place the reader cannot read (an unclosed string, say) is
//!    [`FormulaError::Malformed`]. An escape with an upper-case `X`
//!    (`_X0041_`), in a string too, is [`FormulaError::Malformed`] with
//!    `MalformedReason::UpperCaseEscape`.
//! 7. **Length**: a formula of more than [`MAX_FORMULA_UNITS`] UTF-16 code
//!    units, counted after the prefixes are put on, is
//!    [`FormulaError::TooLong`].
//! 8. **What it returns**: the text and [`Prepared::spills`].
//!
//! # Sources
//!
//! The length is Excel's "Length of formula contents" (Excel specifications
//! and limits). The prefixes are the table's, from [MS-XLSX] §2.2.3
//! Functions and workbooks Excel saved; `_xlpm.` is as `xlsx_graft_formula`
//! reads it.

mod error;

pub use error::FormulaError;

use crate::xstring::escaped;
use std::collections::HashSet;
use xlsx_graft_compat::{Feature, Known, look_up, unprefixed};
use xlsx_graft_formula::{Formula, Location, Span, Splice, TokenKind, analyze, unprefixed_params};

/// The most UTF-16 code units a formula may have: Excel's "Length of formula
/// contents".
pub const MAX_FORMULA_UNITS: usize = 8_192;

/// A formula ready to write.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Prepared {
    /// The formula to write, its `_xHHHH_` escapes undone: the cell writer
    /// makes them.
    pub text: String,
    /// Whether the formula calls a function whose row of the table requires
    /// dynamic arrays (`Feature::DynamicArray`, such as FILTER or
    /// SEQUENCE), so it may spill. Only such functions count: ANCHORARRAY and
    /// SINGLE have no row in `xlsx_graft_compat::functions()` (their prefix
    /// comes from the baseline), so a formula of ANCHORARRAY alone has
    /// `spills` false. Whether to write a dynamic array is for the caller to
    /// decide.
    pub spills: bool,
}

/// Makes `formula`, in the form the module describes, into the text a
/// workbook stores.
///
/// # Errors
///
/// A [`FormulaError`] says which of the module's promises `formula` breaks.
/// The checks run in this order and the first break found is the one
/// returned: a leading `=` ([`FormulaError::LeadingEquals`]), a place the
/// reader cannot read ([`FormulaError::Malformed`]), `#` and `@` (in the
/// order they appear: [`FormulaError::SpillOperator`],
/// [`FormulaError::ImplicitIntersection`]), a function with no prefix in the
/// table ([`FormulaError::PrefixUnknown`], the first call in the formula),
/// and the length of the text to write ([`FormulaError::TooLong`]).
pub fn prepare(formula: &str) -> Result<Prepared, FormulaError> {
    let read = analyze(&escaped(formula));
    refuse(&read)?;
    let (text, spills) = put(&read)?;
    let units = text.encode_utf16().count();
    if units > MAX_FORMULA_UNITS {
        return Err(FormulaError::TooLong { units });
    }
    Ok(Prepared { text, spills })
}

/// An error for a leading `=`, a place that cannot be read, `#` or `@`.
fn refuse(read: &Formula) -> Result<(), FormulaError> {
    let mut tokens = read
        .tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Whitespace);
    if tokens
        .next()
        .is_some_and(|token| read.slice(token.span) == "=")
    {
        return Err(FormulaError::LeadingEquals);
    }
    if let Some(place) = read.facts.malformed.first() {
        return Err(FormulaError::Malformed {
            reason: place.reason,
        });
    }
    for token in read.tokens.iter().filter(|t| t.kind == TokenKind::Operator) {
        match read.slice(token.span) {
            "#" => return Err(FormulaError::SpillOperator),
            "@" => return Err(FormulaError::ImplicitIntersection),
            _ => {}
        }
    }
    Ok(())
}

/// The text of `read` with `_xlpm.` and the prefixes put on, and whether a
/// function that requires dynamic arrays is called.
fn put(read: &Formula) -> Result<(String, bool), FormulaError> {
    let params = unprefixed_params(read);
    let mut edits: Vec<(Span, &str)> = (params.iter())
        .map(|word| {
            (
                Span {
                    start: word.start,
                    end: word.start,
                },
                "_xlpm.",
            )
        })
        .collect();
    let bound: HashSet<usize> = params.iter().map(|word| word.start).collect();
    let mut spills = false;
    let calls = (read.facts.calls.iter()).filter(|call| {
        !call.passed
            && call.location == Location::default()
            && unprefixed(&call.prefix).is_empty()
            && !bound.contains(&call.span.start)
    });
    for call in calls {
        let looked = look_up(&call.name);
        let (prefix, dynamic) = match looked.known {
            Known::Versioned { row, .. } => {
                (row.prefix, row.requires.contains(&Feature::DynamicArray))
            }
            Known::Baseline { baseline, .. } => (baseline.prefix, false),
            _ => continue,
        };
        let Some(prefix) = prefix.as_str() else {
            return Err(FormulaError::PrefixUnknown { name: looked.name });
        };
        spills |= dynamic;
        if call.prefix != prefix {
            let (start, end) = (
                call.span.start,
                call.span.start.saturating_add(call.prefix.len()),
            );
            edits.push((Span { start, end }, prefix));
        }
    }
    edits.sort_by_key(|(span, _)| span.start);
    let mut splice = Splice::new(&read.text);
    for (span, with) in edits {
        splice.replace(span, with);
    }
    Ok((splice.finish(), spills))
}

#[cfg(test)]
mod tests;
