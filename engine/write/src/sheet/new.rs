//! [`NewWorksheet`]: the worksheet part of a sheet added to a workbook, a
//! [`PartWriter`] to give to
//! [`StructureEdit::add_sheet`](crate::structure::StructureEdit::add_sheet),
//! with its rows, the elements around them and its data validations.

use super::dimension::write_dimension;
use super::{
    ChildPlacer, Columns, DataValidations, Due, FrozenPanes, MergedCells, RootChild, SheetFormat,
    SheetProtection, WorksheetChild,
};
use crate::structure::{MAIN, RELATIONSHIPS, flavor};
use crate::{PartWriter, SpooledRows, WriteError};
use std::io::Write;

/// The worksheet of a sheet added to a workbook: the rows written with a
/// [`RowsWriter`](crate::RowsWriter) and the elements around them. A field
/// that is `None` is not written, except `rows`, whose `None` is an empty
/// `sheetData`, and `panes`, whose `None` is a `sheetViews` that freezes
/// nothing ([`FrozenPanes::write_sheet_views`] says why it is always
/// written).
///
/// [`NewWorksheet::new`] gives a worksheet with every field `None`; set the
/// fields to write. `write` writes the root with the Transitional or Strict
/// namespaces, as `strict` says, a `dimension` that is the extent of the cells of
/// `rows` (`A1` when there are none), and each element at the place
/// [`ChildPlacer`] gives it among the root's children
/// (ECMA-376-1:2016 §18.3.1.99). No `tabSelected` is written. Data
/// validations of SpreadsheetML itself are written as `dataValidations`, and
/// those of the x14 extension in an `ext` of `extLst`.
///
/// ```
/// use xlsx_graft_cell::{CellValue, DateSystem};
/// use xlsx_graft_spool::MemorySpools;
/// use xlsx_graft_write::sheet::{FrozenPanes, NewWorksheet};
/// use xlsx_graft_write::{PartWriter, Row, RowCell, RowsWriter};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut spools = MemorySpools;
/// let mut writer = RowsWriter::new(&mut spools, 1 << 20, DateSystem::Base1900);
/// let cells = [RowCell::new(2, None, CellValue::Integer(7))];
/// writer.push(&Row::new(3, &cells))?;
///
/// let mut sheet = NewWorksheet::new(false);
/// sheet.rows = Some(writer.finish()?);
/// sheet.panes = Some(FrozenPanes::new(1, 0)?);
/// let mut bytes = Vec::new();
/// sheet.write(&mut bytes)?;
/// let xml = String::from_utf8(bytes)?;
/// let at = |name| xml.find(name).ok_or(name);
/// // The order of ECMA-376-1:2016 §18.3.1.99.
/// assert!(xml.contains(r#"<dimension ref="B3"/>"#));
/// assert!(at("<dimension")? < at("<sheetViews>")?);
/// assert!(at("<sheetViews>")? < at("<sheetData>")?);
/// assert!(xml.contains(r#"<row r="3"><c r="B3"><v>7</v></c></row>"#));
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub struct NewWorksheet {
    /// Whether the workbook is Strict: the root is written in the Strict
    /// namespaces, else in the Transitional ones. See
    /// [`StructureEdit::strict`](crate::structure::StructureEdit::strict).
    pub strict: bool,
    /// The rows of `sheetData`. Read [`SpooledRows::truncated`] before
    /// setting this field: it is the number of strings cut to 32,767 UTF-16
    /// code units, and `NewWorksheet` does not report that number.
    pub rows: Option<SpooledRows>,
    /// The `sheetFormatPr`.
    pub format: Option<SheetFormat>,
    /// The `cols`.
    pub columns: Option<Columns>,
    /// The frozen panes of the `sheetViews`. `None` writes a `sheetViews`
    /// with one `sheetView` that freezes nothing.
    pub panes: Option<FrozenPanes>,
    /// The `mergeCells`.
    pub merges: Option<MergedCells>,
    /// The `sheetProtection`.
    pub protection: Option<SheetProtection>,
    /// The `dataValidations`, and the data validations of the x14 extension
    /// in the `extLst`.
    pub validations: Option<DataValidations>,
}

impl NewWorksheet {
    /// A worksheet in the Strict namespaces when `strict`, with every other
    /// field `None`.
    #[must_use]
    pub fn new(strict: bool) -> Self {
        Self {
            strict,
            rows: None,
            format: None,
            columns: None,
            panes: None,
            merges: None,
            protection: None,
            validations: None,
        }
    }

    /// The kinds of child the worksheet writes: `dimension` and `sheetViews`
    /// always, the kind of each other field that is set (`dataValidations` for
    /// `validations`, which writes nothing with no rule of SpreadsheetML
    /// itself), and `extLst` when `validations` has a rule of the x14
    /// extension. A kind added to this list needs its own arm in `write_due`
    /// and a value in the test helper `full()`.
    fn kinds(&self) -> impl Iterator<Item = WorksheetChild> {
        [
            Some(WorksheetChild::Dimension),
            self.format.as_ref().map(|_| WorksheetChild::SheetFormatPr),
            self.columns.as_ref().map(|_| WorksheetChild::Cols),
            Some(WorksheetChild::SheetViews),
            self.merges.as_ref().map(|_| WorksheetChild::MergeCells),
            self.protection
                .as_ref()
                .map(|_| WorksheetChild::SheetProtection),
            self.validations
                .as_ref()
                .map(|_| WorksheetChild::DataValidations),
            (self.validations.as_ref())
                .filter(|v| v.has_extension())
                .map(|_| WorksheetChild::ExtLst),
        ]
        .into_iter()
        .flatten()
    }

    /// Writes the child of the kind `due` names, with no prefix. `due` is
    /// one of the kinds [`kinds`](Self::kinds) lists, so the value of that
    /// kind is set. The `_` arm writes `extLst`, the one kind of `kinds`
    /// that no other arm matches.
    fn write_due(&mut self, out: &mut dyn Write, due: Due) -> Result<(), WriteError> {
        match due.child {
            WorksheetChild::Dimension => {
                write_dimension(out, "", self.rows.as_ref().and_then(SpooledRows::cells))?;
            }
            WorksheetChild::SheetFormatPr => {
                self.format.iter().try_for_each(|v| v.write(out, ""))?
            }
            WorksheetChild::Cols => self.columns.iter().try_for_each(|v| v.write(out, ""))?,
            WorksheetChild::SheetViews => {
                (self.panes.unwrap_or(FrozenPanes::NONE)).write_sheet_views(out, "")?;
            }
            WorksheetChild::MergeCells => self.merges.iter().try_for_each(|v| v.write(out, ""))?,
            WorksheetChild::SheetProtection => {
                (self.protection.iter()).try_for_each(|v| v.write(out, ""))?;
            }
            WorksheetChild::DataValidations => {
                (self.validations.iter_mut()).try_for_each(|v| v.write(out))?;
            }
            _ => self.write_ext_lst(out)?,
        }
        Ok(())
    }

    /// Writes `<extLst>` around the `ext` of each field that has one.
    fn write_ext_lst(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        out.write_all(b"<extLst>")?;
        (self.validations.iter_mut()).try_for_each(|v| v.write_extension(out))?;
        out.write_all(b"</extLst>")?;
        Ok(())
    }
}

impl PartWriter for NewWorksheet {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let at = flavor(self.strict);
        let main = MAIN.get(at).copied().unwrap_or_default();
        let rels = RELATIONSHIPS.get(at).copied().unwrap_or_default();
        write!(
            out,
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"{main}\" xmlns:r=\"{rels}\">"
        )?;
        let mut placer = ChildPlacer::new(self.kinds());
        for due in placer
            .start(RootChild::Table(WorksheetChild::SheetData))
            .due
        {
            self.write_due(out, due)?;
        }
        match self.rows.as_mut() {
            Some(rows) => {
                out.write_all(b"<sheetData>")?;
                rows.write_sheet_data(out)?;
                out.write_all(b"</sheetData>")?;
            }
            None => out.write_all(b"<sheetData/>")?,
        }
        for due in placer.finish() {
            self.write_due(out, due)?;
        }
        out.write_all(b"</worksheet>")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
