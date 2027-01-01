//! The `tableParts` element (ECMA-376-1:2016 §18.3.1.95) and its `tablePart`s,
//! each naming the relationship to a table part of the sheet.

use super::id_prefix::IdPrefix;
use std::io::{self, Write};

/// Writes a `tablePart` for each relationship `Id` of `ids`. `prefix` goes
/// before the element name.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_parts(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    ids: &[String],
) -> io::Result<()> {
    for value in ids {
        write!(out, "<{prefix}tablePart")?;
        id.write(out, prefix, value)?;
        out.write_all(b"/>")?;
    }
    Ok(())
}

/// Writes a new `tableParts` of the relationship `Id`s `ids`, one or more.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_table_parts(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    ids: &[String],
) -> io::Result<()> {
    write!(out, "<{prefix}tableParts count=\"{}\">", ids.len())?;
    write_parts(out, prefix, id, ids)?;
    write!(out, "</{prefix}tableParts>")
}
