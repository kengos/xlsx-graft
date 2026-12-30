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
//!    front and not passed as a value) has the written `_xlfn.` and `_xlws.`
//!    taken off and the table's put back; the name stays as written
//!    (`xlookup(` is `_xlfn.xlookup(`). Whitespace between the name and `(`
//!    is [`FormulaError::SpaceBeforeParen`]: Excel does not read it as a
//!    call (Excel for Mac 16.115.2, observed 2026-11-30 with
//!    `make excel:save-formulas`, refuses `XLOOKUP (2,A1:C1,A1:C1)`). A
//!    formula written with `prepare` and read with `analyze` states the same
//!    call names, each with the table's prefix.
//! 2. **No prefix to write**: a call of a function whose prefix the table
//!    does not say (ENCODEURL, CALL, COPILOT, REGISTER.ID) is
//!    [`FormulaError::PrefixUnknown`].
//! 3. **Left as written**: a name the table lacks (`foo (B1:C1)` too, which
//!    Excel reads as the intersection of the name and the range), a word
//!    with `_xludf.`, `_xleta.` or any prefix other than none, `_xlfn.`,
//!    `_xlws.` and `_xlfn._xlws.` (letter case aside), a call with a sheet in
//!    front, and a function passed as a value.
//! 4. **LET and LAMBDA**: `_xlpm.` is put before each parameter's name and
//!    the words in its scope that name it, and a LAMBDA's `[y]` (an argument
//!    but the last) is written `_xlop.y`, as Excel saves a parameter that may
//!    be left out (`xlsx_graft_formula::unprefixed_params`); a call of a word
//!    that names a parameter (`f(2)`) is not looked up in the table. A word
//!    that has `_xlpm.` or `_xlop.` is kept. A LET or LAMBDA is read only when
//!    `(` directly follows its name.
//! 5. **Operators**: `#` after a reference (`A1#`) is
//!    [`FormulaError::SpillOperator`] and `@` is
//!    [`FormulaError::ImplicitIntersection`]; neither is converted. Write
//!    `ANCHORARRAY(A1)` and `SINGLE(...)`. `T[@a]` is a structured reference
//!    and is kept.
//! 6. **Not a formula**: a leading `=` is [`FormulaError::LeadingEquals`],
//!    a text that is empty or only white space is [`FormulaError::Empty`],
//!    and a place the reader cannot read (an unclosed string, say) is
//!    [`FormulaError::Malformed`]. An escape with an upper-case `X`
//!    (`_X0041_`), in a string too, is [`FormulaError::Malformed`] with
//!    `MalformedReason::UpperCaseEscape`.
//! 7. **Parameter order**: a LAMBDA with a required parameter after one that
//!    may be left out (`LAMBDA([x],y,x)`, or `_xlop.x` then `_xlpm.y`) is
//!    [`FormulaError::RequiredAfterOptional`]: Excel for Mac refused
//!    `LAMBDA([x],y,x)(,1)`. Write the optional parameters last.
//! 8. **Length**: a formula of more than [`MAX_FORMULA_UNITS`] UTF-16 code
//!    units, counted after the prefixes are put on, is
//!    [`FormulaError::TooLong`].
//! 9. **What it returns**: the text and [`Prepared::spills`].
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
use xlsx_graft_formula::{
    Formula, Location, Span, Splice, TokenKind, analyze, required_after_optional, unprefixed_params,
};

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
    /// SEQUENCE), or calls LAMBDA anywhere (`LAMBDA(`), so it may spill. Only
    /// such functions count: ANCHORARRAY and SINGLE have no row in
    /// `xlsx_graft_compat::functions()` (their prefix comes from the
    /// baseline), so a formula of ANCHORARRAY alone has `spills` false.
    /// Whether to write a dynamic array is for the caller to decide.
    ///
    /// LAMBDA counts wherever it is called, which is more often than Excel
    /// makes a dynamic array: Excel for Mac 16.115.2 (2026-11-30,
    /// `make excel:save-formulas`) did not save `SUM(1,LAMBDA(x,x)(1))`,
    /// `LET(f,LAMBDA(x,x),1)` and `LAMBDA(x,x)` alone as dynamic arrays, and
    /// did save `LAMBDA(x,x)(1)` and `IF(FALSE,LAMBDA(x,x)(1),1)` as ones.
    /// The engine does not infer whether the result is an array, so `spills`
    /// is true more often than Excel makes a dynamic array. That is the safe
    /// side: Excel gives a formula written as a dynamic array of one cell the
    /// same result as an ordinary formula, while Excel reads a formula it
    /// would make a dynamic array, written as an ordinary formula, with `@`
    /// in front, which can change its result. A LAMBDA held by a defined name
    /// and called as `MyFn(1)` is not seen.
    pub spills: bool,
}

/// Makes `formula`, in the form the module describes, into the text a
/// workbook stores.
///
/// # Errors
///
/// A [`FormulaError`] says which of the module's promises `formula` breaks.
/// The checks run in this order and the first break found is the one
/// returned: a leading `=` ([`FormulaError::LeadingEquals`]), a text
/// that is empty or only white space ([`FormulaError::Empty`]), a place the
/// reader cannot read ([`FormulaError::Malformed`]), `#` and `@` (in the
/// order they appear: [`FormulaError::SpillOperator`],
/// [`FormulaError::ImplicitIntersection`]), a LAMBDA parameter that is
/// required after an optional one
/// ([`FormulaError::RequiredAfterOptional`]), a function of the table or the
/// baseline with whitespace before its `(`
/// ([`FormulaError::SpaceBeforeParen`]) or with no prefix in the table
/// ([`FormulaError::PrefixUnknown`]), the first call in the formula for
/// which either holds (the whitespace one when a call has both), and the
/// length of the text to write ([`FormulaError::TooLong`]).
pub fn prepare(formula: &str) -> Result<Prepared, FormulaError> {
    let read = analyze(&escaped(formula));
    refuse(formula, &read)?;
    let (text, spills) = put(&read)?;
    let units = text.encode_utf16().count();
    if units > MAX_FORMULA_UNITS {
        return Err(FormulaError::TooLong { units });
    }
    Ok(Prepared { text, spills })
}

/// Whether `read` starts with `=`, whitespace before it aside.
pub(crate) fn starts_with_equals(read: &Formula) -> bool {
    (read.tokens.iter())
        .find(|token| token.kind != TokenKind::Whitespace)
        .is_some_and(|token| read.slice(token.span) == "=")
}

/// Whether `formula` holds no formula: it is empty or only white space.
pub(crate) fn is_blank(formula: &str) -> bool {
    formula.trim().is_empty()
}

/// An error for a leading `=`, a `formula` with no text, a place of `read`
/// (`formula`, read) that cannot be read, `#` or `@`, or a LAMBDA parameter
/// that is required after an optional one.
fn refuse(formula: &str, read: &Formula) -> Result<(), FormulaError> {
    if starts_with_equals(read) {
        return Err(FormulaError::LeadingEquals);
    }
    if is_blank(formula) {
        return Err(FormulaError::Empty);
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
    if let Some(late) = required_after_optional(read).into_iter().next() {
        return Err(FormulaError::RequiredAfterOptional { name: late.name });
    }
    Ok(())
}

/// The text of `read` with `_xlpm.`, `_xlop.` and the prefixes put on, and
/// whether a function that requires dynamic arrays, or LAMBDA, is called.
fn put(read: &Formula) -> Result<(String, bool), FormulaError> {
    let params = unprefixed_params(read);
    let mut edits: Vec<(Span, String)> = (params.iter())
        .map(|param| {
            let name = read.slice(param.name);
            (param.span, format!("{}{name}", param.prefix))
        })
        .collect();
    let bound: HashSet<usize> = params.iter().map(|param| param.name.start).collect();
    let spaced: HashSet<usize> = (read.tokens.iter())
        .filter(|token| token.kind == TokenKind::Whitespace)
        .map(|token| token.span.start)
        .collect();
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
            Known::Versioned { row, .. } => (
                row.prefix,
                row.requires.contains(&Feature::DynamicArray) || row.name == "LAMBDA",
            ),
            Known::Baseline { baseline, .. } => (baseline.prefix, false),
            _ => continue,
        };
        if spaced.contains(&call.span.end) {
            return Err(FormulaError::SpaceBeforeParen { name: looked.name });
        }
        let Some(prefix) = prefix.as_str() else {
            return Err(FormulaError::PrefixUnknown { name: looked.name });
        };
        spills |= dynamic;
        if call.prefix != prefix {
            let (start, end) = (
                call.span.start,
                call.span.start.saturating_add(call.prefix.len()),
            );
            edits.push((Span { start, end }, prefix.to_owned()));
        }
    }
    edits.sort_by_key(|(span, _)| span.start);
    let mut splice = Splice::new(&read.text);
    for (span, with) in edits {
        splice.replace(span, &with);
    }
    Ok((splice.finish(), spills))
}

#[cfg(test)]
mod tests;
