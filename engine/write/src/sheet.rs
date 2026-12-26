//! The parts of a worksheet that a new sheet and an edit of an existing one
//! write the same way: the order of the root's children, where the kinds a
//! caller writes go among them, and the values written in `cols`, `row`,
//! `sheetFormatPr`, `sheetViews`, `mergeCells` and `sheetProtection`.
//!
//! - **The order** (`child.rs`, `placer.rs`): [`WorksheetChild`] lists the 39
//!   children of CT_Worksheet in the order of ECMA-376-1:2016 §18.3.1.99.
//!   A caller names the kinds it writes, replaces or edits, and
//!   [`ChildPlacer`] says, as the caller reads the root's children in
//!   document order, before which one each is written. A caller that edits
//!   a worksheet read from a workbook and a caller that writes a new
//!   worksheet use the same `ChildPlacer`.
//! - **The values** (`range.rs`, `columns.rs`, `rows.rs`, `format.rs`,
//!   `panes.rs`, `merges.rs`, `protection.rs`, `password.rs`): a
//!   [`CellRange`], [`ColumnWidth`], [`Columns`], [`RowHeight`],
//!   [`SheetFormat`], [`FrozenPanes`], [`MergedCells`], [`SheetProtection`]
//!   and [`PasswordHash`] are made by `new` (or `sha512`), which refuses what
//!   Excel cannot hold with a [`SheetError`], so any value `new` returned can
//!   be written without another check.
//! - **The elements**: each type that is an element writes it with `write`
//!   (or `write_sheet_views`) as raw bytes to a `&mut dyn Write`, with the
//!   root's prefix and `:` (or `""`) before each element name; numbers are
//!   written as a cell's value is ([`xlsx_graft_cell::number_text`]), cell
//!   references as [`CellRef`](xlsx_graft_cell::CellRef) writes them. An
//!   element with nothing in it (no merged cells, no column widths) is not
//!   written. Tests that read the written XML back (verify, read) belong to
//!   the pull requests that call these writers.
//!
//! - **Editing a worksheet in a package** (`edit.rs`): a [`SheetEdit`] reads a
//!   worksheet part once, checks each call (merge and unmerge cells, set column
//!   widths and row heights, freeze panes, protect, add and remove data
//!   validations) against what it read and the calls before, and writes the
//!   changes as one [`PartRewriter`](crate::PartRewriter) given to
//!   [`PackageEdit::replace`](crate::PackageEdit::replace): it streams the part,
//!   writes the elements a call changed with the writers above, places the kinds
//!   the part lacks with the same [`ChildPlacer`], and writes every other byte
//!   as it was. Call
//!   [`StructureEdit::apply`](crate::structure::StructureEdit::apply) before
//!   [`SheetEdit::apply`].
//!
//! - **A new worksheet** (`new.rs`, `dimension.rs`): a [`NewWorksheet`] is the
//!   [`PartWriter`](crate::PartWriter) of a sheet added with
//!   [`StructureEdit::add_sheet`](crate::structure::StructureEdit::add_sheet).
//!   It writes the rows of a [`RowsWriter`](crate::RowsWriter), a
//!   `dimension` made from the extent of their cells, and the values of
//!   `SheetFormat`, `Columns`, `FrozenPanes`, `MergedCells`,
//!   `SheetProtection` and [`DataValidations`], each at the place
//!   [`ChildPlacer`] gives it, the x14 data validations in an `extLst`.
//!
//! - **Data validations** (`validation.rs`, `comparison.rs`, `sqref.rs`,
//!   `element_spool.rs`, `rule_ranges.rs`, `follow.rs`): [`DataValidation::new`] checks a
//!   [`ValidationRule`] (its [`Sqref`], its [`Bound`]s and [`Comparison`],
//!   its formulas and texts) and says whether it goes into SpreadsheetML
//!   itself or the x14 extension, and a [`DataValidationsWriter`] holds the
//!   rules of a sheet as XML, in memory or a spool, and refuses a rule that
//!   shares a cell with an earlier one. The formulas of the x14 extension
//!   follow the renames and deletes made after the rule was added
//!   ([`DataValidation::added_after`]).
//!
//! # Examples
//!
//! A [`NewWorksheet`] writes the elements it is given in the order of the
//! schema, with a `dimension` of the cells of its rows:
//!
//! ```
//! use xlsx_graft_cell::{CellValue, DateSystem};
//! use xlsx_graft_spool::MemorySpools;
//! use xlsx_graft_write::sheet::{
//!     CellRange, ColumnWidth, Columns, FrozenPanes, MergedCells, NewWorksheet, PasswordHash,
//!     SheetProtection,
//! };
//! use xlsx_graft_write::{PartWriter, Row, RowCell, RowsWriter};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut spools = MemorySpools;
//! let mut writer = RowsWriter::new(&mut spools, 1 << 20, DateSystem::Base1900);
//! let cells = [RowCell::new(2, None, CellValue::Integer(7))];
//! writer.push(&Row::new(3, &cells))?;
//!
//! let mut sheet = NewWorksheet::new(false);
//! sheet.rows = Some(writer.finish()?);
//! sheet.columns = Some(Columns::new(vec![ColumnWidth::new(1, 2, 12.5)?])?);
//! sheet.panes = Some(FrozenPanes::new(1, 0)?);
//! sheet.merges = Some(MergedCells::new(vec![CellRange::parse("A1:B2")?])?);
//! sheet.protection = Some(SheetProtection {
//!     password: Some(PasswordHash::sha512("secret", [7; 16], 100_000)?),
//!     ..SheetProtection::default()
//! });
//! let mut bytes = Vec::new();
//! sheet.write(&mut bytes)?;
//! let xml = String::from_utf8(bytes)?;
//! let at = |name| xml.find(name).ok_or(name);
//! assert!(xml.contains(r#"<dimension ref="B3"/>"#));
//! assert!(xml.contains(r#"<row r="3"><c r="B3"><v>7</v></c></row>"#));
//! // The order of ECMA-376-1:2016 §18.3.1.99.
//! assert!(at("<dimension")? < at("<sheetViews>")?);
//! assert!(at("<sheetViews>")? < at("<cols>")?);
//! assert!(at("<cols>")? < at("<sheetData>")?);
//! assert!(at("</sheetData>")? < at("<sheetProtection")?);
//! assert!(at("<sheetProtection")? < at("<mergeCells")?);
//! # Ok(())
//! # }
//! ```

mod base64;
mod cached;
mod child;
mod columns;
mod comparison;
mod dimension;
mod edit;
mod element_spool;
mod error;
mod follow;
mod format;
mod merges;
mod new;
mod panes;
mod password;
mod placer;
mod protection;
mod range;
mod rows;
mod rule_ranges;
mod sqref;
mod validation;
mod x14;

use std::io::{self, Write};
use xlsx_graft_cell::xml_attribute;

pub use cached::CachedValues;
pub use child::WorksheetChild;
pub use columns::{ColumnWidth, Columns};
pub use comparison::{Bound, Comparison};
pub use edit::{MergeAllError, SheetEdit, TableHeader};
pub use error::{CellValueReason, SheetError};
pub use format::SheetFormat;
pub use merges::MergedCells;
pub use new::NewWorksheet;
pub use panes::FrozenPanes;
pub use password::PasswordHash;
pub use placer::{ChildPlacer, Due, Placement, RootChild, Slot};
pub use protection::SheetProtection;
pub use range::CellRange;
pub use rows::RowHeight;
pub use sqref::Sqref;
pub use validation::{
    Alert, AlertStyle, DataValidation, DataValidationError, DataValidations, DataValidationsWriter,
    ListSource, Prompt, ValidationKind, ValidationRule, ValidationText,
};

/// Writes the attributes, each as ` name="value"` with the value written as
/// an XML attribute.
fn write_attributes(out: &mut dyn Write, attributes: &[(&str, String)]) -> io::Result<()> {
    for (name, value) in attributes {
        write!(out, " {name}=\"")?;
        xml_attribute(value, |piece| out.write_all(piece.as_bytes()))?;
        out.write_all(b"\"")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
