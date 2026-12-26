//! `escaped`: a text as an `ST_Xstring` value, which the structure edit
//! writes the names and formulas of defined names in, which
//! `formula::prepare` and `formula::prepare_rule` give to `analyze` to read a
//! formula's text the way a workbook's own text is read, and which a data
//! validation writes its formulas in. `escaped_attribute` is the same for an
//! attribute value.

use std::convert::Infallible;
use xlsx_graft_cell::{escape, escape_attribute};

/// `text` as an ST_Xstring value (ECMA-376-1:2016 §22.9.2.19): its
/// `_xHHHH_` escapes made, the form a defined name's `name` and text are
/// written in. `formula::prepare` does not write with it: it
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

/// `text` as an ST_Xstring value written in an XML attribute
/// ([`escape_attribute`]).
pub(crate) fn escaped_attribute(text: &str) -> String {
    let mut out = String::new();
    escape_attribute::<Infallible>(text, |piece| {
        out.push_str(piece);
        Ok(())
    })
    .unwrap_or_default();
    out
}
