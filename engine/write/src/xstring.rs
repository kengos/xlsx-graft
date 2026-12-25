//! `escaped`: a text as an `ST_Xstring` value, which the structure edit
//! compares and writes the names and formulas of defined names in, and which
//! `formula::prepare` gives to `analyze` to read a formula's text the way a
//! workbook's own text is read, and `unescaped`, which undoes the escapes.

use std::convert::Infallible;
use xlsx_graft_cell::{escape, unescape};

/// `text` as an ST_Xstring value (ECMA-376-1:2016 §22.9.2.19): its
/// `_xHHHH_` escapes made, the form a defined name's `name` and text are
/// compared and written in. `formula::prepare` does not write with it: it
/// gives the escaped text to `analyze`, which undoes the escapes again.
pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::new();
    escape::<Infallible>(text, |piece| {
        out.push_str(piece);
        Ok(())
    })
    .unwrap_or_default();
    out
}

/// `text` with its `_xHHHH_` escapes undone.
pub(crate) fn unescaped(text: &str) -> String {
    let mut out = String::new();
    unescape::<Infallible>(text, true, |piece| {
        out.push_str(piece);
        Ok(())
    })
    .unwrap_or_default();
    out
}
