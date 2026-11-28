//! [`BlankStyles`]: the styles part of a workbook that has none, made from
//! the built-in workbook's styles text, and the content type and
//! relationship type the part is added to a package with.

use super::part::write_error;
use super::{StyleError, StyleLimits, StylesEdit};
use std::io::Write;
use xlsx_graft_write::blank::{self, DefaultFont};
use xlsx_graft_write::{PartWriter, WriteError};

/// The content type of a styles part (ECMA-376-1:2016 §12.3.20), the `Override`
/// that `PackageEdit::add` writes for the part.
pub const STYLES_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml";

/// The `Type` of the relationship from the workbook part to the styles part
/// in a Transitional workbook (ECMA-376-1:2016 §12.3.20).
pub const STYLES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

/// The styles part of a workbook that has none: the text of the built-in
/// workbook's styles part (one font, the two reserved fills, one border, one
/// cell style format, the cell format 0 and the cell style `Normal`, in the
/// default font) read as a [`StylesEdit`], to which cell formats are added
/// before the part is written.
///
/// It is made by [`StylesEdit::blank`]. [`edit_mut`](Self::edit_mut) gives
/// the [`StylesEdit`], whose [`cell_format`](StylesEdit::cell_format) says the
/// index a cell's `s` has. As a [`PartWriter`], it writes the built-in text
/// with the cell formats, fonts, fills, borders and number formats added.
///
/// The font of the part is fixed to Calibri 11 (`DefaultFont::default()`). A
/// workbook made by `blank::package` with a `Defaults` of another font alone
/// has no `sheetFormatPr` in its worksheets, so after the part replaces the
/// styles part of that workbook the font of the Normal cell style is Calibri
/// 11, not the font the caller chose, and Excel computes the row height from
/// Calibri 11. When the `Defaults` has a row height, the `defaultRowHeight`
/// of the worksheets is that height, and the font of the Normal cell style
/// is Calibri 11 as well.
///
/// The text is in the Transitional namespace of SpreadsheetML, so the part
/// must not be added to a Strict workbook, whose parts are all in the Strict
/// namespace. Adding the part to the package is the caller's job: a
/// `PackageEdit::add` of `STYLES_CONTENT_TYPE` with a `Link` from the
/// workbook part of type `STYLES_RELATIONSHIP_TYPE`.
///
/// ```
/// use xlsx_graft_style::{
///     BlankStyles, Font, STYLES_CONTENT_TYPE, STYLES_RELATIONSHIP_TYPE, Style, StyleLimits,
///     StylesEdit,
/// };
/// use xlsx_graft_write::{Link, LinkSource, PackageEdit};
/// use xlsx_graft_package::{ContentType, PartName};
///
/// # fn add<R: std::io::Read + std::io::Seek>(
/// #     edit: &mut PackageEdit<'_, R>,
/// #     workbook: PartName,
/// # ) -> Result<u32, Box<dyn std::error::Error>> {
/// let mut styles: BlankStyles = StylesEdit::blank(&StyleLimits::default())?;
/// let bold = Style {
///     font: Some(Font { bold: Some(true), ..Default::default() }),
///     ..Default::default()
/// };
/// // The `s` of the cells that are bold.
/// let index = styles.edit_mut().cell_format(0, &bold)?;
/// edit.add(
///     PartName::parse("/xl/styles.xml").map_err(|reason| format!("{reason:?}"))?,
///     ContentType::parse(STYLES_CONTENT_TYPE).ok_or("the content type")?,
///     Box::new(styles),
///     Some(Link {
///         source: LinkSource::Part(workbook),
///         rel_type: STYLES_RELATIONSHIP_TYPE.to_owned(),
///     }),
/// )?;
/// # Ok(index)
/// # }
/// ```
#[derive(Debug)]
pub struct BlankStyles {
    /// The built-in styles text, which the edit was read from.
    text: String,
    edit: StylesEdit,
}

impl StylesEdit {
    /// The styles part of a workbook that has none: the built-in workbook's
    /// styles text for the default font, read under `limits` (the same state
    /// as [`StylesEdit::read`] gives for that text).
    ///
    /// The font of the part is fixed to Calibri 11 (`DefaultFont::default()`).
    /// A workbook made by `blank::package` with a `Defaults` of another font
    /// alone has no `sheetFormatPr` in its worksheets, so after the part
    /// replaces the styles part of that workbook the font of the Normal cell
    /// style is Calibri 11, not the font the caller chose, and Excel computes
    /// the row height from Calibri 11. When the `Defaults` has a row height,
    /// the `defaultRowHeight` of the worksheets is that height, and the font
    /// of the Normal cell style is Calibri 11 as well. The text uses the
    /// Transitional namespace of SpreadsheetML, so the part is for a
    /// Transitional workbook and must not be added to a Strict workbook.
    ///
    /// # Errors
    ///
    /// [`StyleError::TooMany`] when `limits.max_items_read` is smaller than
    /// the number of items in a list of the text, and [`StyleError::Invalid`]
    /// when `limits.xml` refuses the text.
    pub fn blank(limits: &StyleLimits) -> Result<BlankStyles, StyleError> {
        let text = blank::styles(&DefaultFont::default());
        let edit = Self::read(text.as_bytes(), limits)?;
        Ok(BlankStyles { text, edit })
    }
}

impl BlankStyles {
    /// Gives the [`StylesEdit`], to read it.
    #[must_use]
    pub fn edit(&self) -> &StylesEdit {
        &self.edit
    }

    /// Gives the [`StylesEdit`], to add cell formats to it with
    /// [`cell_format`](StylesEdit::cell_format).
    pub fn edit_mut(&mut self) -> &mut StylesEdit {
        &mut self.edit
    }
}

impl PartWriter for BlankStyles {
    /// Writes the built-in styles text with what was added to the edit, as
    /// [`StylesEdit::rewrite`] does, with its errors as `write_error` gives
    /// them.
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        self.edit
            .rewrite(&mut self.text.as_bytes(), out)
            .map_err(write_error)
    }
}
