//! [`Hyperlink`]: a link on cells of a sheet, and the `hyperlinks` element
//! (ECMA-376-1:2016 §18.3.1.48) that holds the links of a sheet.

use super::id_prefix::IdPrefix;
use super::{CellRange, write_attributes};
use crate::xstring::escaped;
use std::io::{self, Write};

/// A link on a cell or a range of a sheet: a `hyperlink` element
/// (ECMA-376-1:2016 §18.3.1.47). Any value is written; the limits of Excel (a
/// tooltip of 255 characters, 65,530 links in a sheet) are the caller's to
/// check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hyperlink {
    /// The cells of the link.
    pub range: CellRange,
    /// The `Id` of the sheet's relationship to what is outside the workbook,
    /// which [`PackageEdit::link_external`](crate::PackageEdit::link_external)
    /// returned.
    pub relationship_id: Option<String>,
    /// The place to go to: a cell, a range or a defined name of the workbook,
    /// or, with a `relationship_id`, what comes after the `#` of the URL.
    pub location: Option<String>,
    /// The text shown when the pointer is over the link.
    pub tooltip: Option<String>,
}

impl Hyperlink {
    /// The type of the relationship of a link to what is outside the workbook,
    /// Strict when `strict`.
    #[must_use]
    pub fn relationship_type(strict: bool) -> &'static str {
        if strict {
            "http://purl.oclc.org/ooxml/officeDocument/relationships/hyperlink"
        } else {
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
        }
    }

    /// Writes the `hyperlink`. `prefix` goes before the element name. The
    /// `location` and the `tooltip` are ST_Xstring values (§22.9.2.19).
    fn write(&self, out: &mut dyn Write, prefix: &str, id: &IdPrefix) -> io::Result<()> {
        write!(out, "<{prefix}hyperlink")?;
        write_attributes(out, &[("ref", self.range.reference())])?;
        if let Some(value) = &self.relationship_id {
            id.write(out, value)?;
        }
        for (name, text) in [("location", &self.location), ("tooltip", &self.tooltip)] {
            if let Some(text) = text {
                write_attributes(out, &[(name, escaped(text))])?;
            }
        }
        out.write_all(b"/>")
    }
}

/// Writes a `hyperlink` for each of `links`.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_links(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    links: &[Hyperlink],
) -> io::Result<()> {
    (links.iter()).try_for_each(|link| link.write(out, prefix, id))
}

/// Writes a new `hyperlinks` of `links`; nothing for none.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_hyperlinks(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    links: &[Hyperlink],
) -> io::Result<()> {
    if links.is_empty() {
        return Ok(());
    }
    write!(out, "<{prefix}hyperlinks>")?;
    write_links(out, prefix, id, links)?;
    write!(out, "</{prefix}hyperlinks>")
}
