//! The x14 extension of a worksheet ([MS-XLSX]): the namespaces of its `x14`
//! and `xm` prefixes, and the start tag of the `ext` that holds it in the
//! worksheet's `extLst`.

use std::io::{self, Write};

/// The namespace of the `x14` prefix.
macro_rules! x14_namespace {
    () => {
        "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"
    };
}

/// The namespace of the `xm` prefix.
macro_rules! xm_namespace {
    () => {
        "http://schemas.microsoft.com/office/excel/2006/main"
    };
}

/// The namespace of the `x14` prefix.
pub(in crate::sheet) const X14: &str = x14_namespace!();

/// The namespace of the `xm` prefix.
pub(in crate::sheet) const XM: &str = xm_namespace!();

/// The declarations of the `x14` and `xm` prefixes, to be written inside a
/// start tag.
pub(in crate::sheet) const DECLARATIONS: &str = concat!(
    " xmlns:x14=\"",
    x14_namespace!(),
    "\" xmlns:xm=\"",
    xm_namespace!(),
    "\""
);

/// Writes `<ext uri="…">` with the declarations of `x14` and `xm`, `prefix`
/// (the prefix of the main namespace and `:`, or `""`) before `ext`.
///
/// # Errors
///
/// The error of `out`.
pub(in crate::sheet) fn open_ext(out: &mut dyn Write, prefix: &str, uri: &str) -> io::Result<()> {
    write!(out, "<{prefix}ext uri=\"{uri}\"{DECLARATIONS}>")
}
