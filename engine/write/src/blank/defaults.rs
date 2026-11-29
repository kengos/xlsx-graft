//! [`Defaults`]: what the caller gives the built-in workbook: the font of its
//! cell format 0 and the default row height of its worksheet.

use super::DefaultFont;
use crate::sheet::{SheetError, SheetFormat};

/// The font of the built-in workbook's cell format 0 and the
/// `sheetFormatPr` of its worksheet (the worksheet has no `sheetFormatPr` when
/// only a font is given).
#[derive(Debug, Clone, PartialEq)]
pub struct Defaults {
    font: DefaultFont,
    sheet_format: Option<SheetFormat>,
}

impl Defaults {
    /// The defaults for a `font` and a `row_height` the caller may give:
    ///
    /// - Neither given: Calibri 11 and `defaultRowHeight="15"` with no
    ///   `customHeight`, the height of a row of Calibri 11. The result equals
    ///   [`Defaults::default`].
    /// - Only a `font` given (Calibri 11 included): that font and no
    ///   `sheetFormatPr` in the worksheet. The `sheetFormatPr` element is
    ///   optional (`minOccurs="0"` in `CT_Worksheet`, ECMA-376-1:2016 §A.2)
    ///   while its `defaultRowHeight` attribute is required (`use="required"`
    ///   in `CT_SheetFormatPr`, §A.2; the element is §18.3.1.81), so the
    ///   worksheet has no `sheetFormatPr` element (one without
    ///   `defaultRowHeight` would not match the schema) and Excel computes the
    ///   row height from the font of the Normal cell style.
    /// - A `row_height` given, with or without a `font`: that font (Calibri 11
    ///   without one) and that height as `defaultRowHeight` with
    ///   `customHeight="1"`.
    ///
    /// # Errors
    ///
    /// [`SheetError::RowHeight`] for a `row_height` that is not finite, is
    /// below 0 or is above 409.
    pub fn new(font: Option<DefaultFont>, row_height: Option<f64>) -> Result<Self, SheetError> {
        let sheet_format = match (&font, row_height) {
            (_, Some(height)) => Some(SheetFormat::custom(height)?),
            (None, None) => Some(SheetFormat::blank()),
            (Some(_), None) => None,
        };
        Ok(Self {
            font: font.unwrap_or_default(),
            sheet_format,
        })
    }

    /// The font of the cell format 0.
    #[must_use]
    pub fn font(&self) -> &DefaultFont {
        &self.font
    }

    /// The `sheetFormatPr` of the worksheet, or `None` when the worksheet has
    /// none (only a font was given).
    #[must_use]
    pub fn sheet_format(&self) -> Option<SheetFormat> {
        self.sheet_format
    }
}

impl Default for Defaults {
    /// Calibri 11 and `defaultRowHeight="15"` without `customHeight`.
    fn default() -> Self {
        Self {
            font: DefaultFont::default(),
            sheet_format: Some(SheetFormat::blank()),
        }
    }
}
