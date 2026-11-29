//! `escaped`: a text as an `ST_Xstring` value, which the structure edit
//! compares and writes the names and formulas of defined names in.

use std::convert::Infallible;
use xlsx_graft_cell::escape;

/// `text` as an ST_Xstring value (ECMA-376-1:2016 §22.9.2.19): its
/// `_xHHHH_` escapes made, the form a defined name's `name` and text are
/// compared and written in.
pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::new();
    escape::<Infallible>(text, |piece| {
        out.push_str(piece);
        Ok(())
    })
    .unwrap_or_default();
    out
}
