//! The `legacyDrawing` child of the root (ECMA-376-1:2016 §18.3.1.99), which names the
//! relationship to the VML part that draws the notes of a sheet.

use super::id_prefix::IdPrefix;
use std::io::{self, Write};

/// Writes a `legacyDrawing` of the relationship `Id` `value`. `prefix` goes
/// before the element name.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_legacy_drawing(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    value: &str,
) -> io::Result<()> {
    write!(out, "<{prefix}legacyDrawing")?;
    id.write(out, prefix, value)?;
    out.write_all(b"/>")
}
