//! `addTable`: a table of a sheet, read whole from its JSON: `name`, the
//! top-left cell `at` of its header, the names of its `columns`, its `lastRow`,
//! its `tableStyle` and its `filterButtons`, checked in that order.

use super::{ContentOp, text};
use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use std::collections::HashMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_xml::is_xml_char;

/// The style of a table whose op gives none.
const DEFAULT_STYLE: &str = "TableStyleMedium2";

/// The table styles built into Excel: `TableStyle`, a family and a number from
/// 1 to the most of the family.
const BUILT_IN_STYLES: [(&str, u8); 3] = [("Light", 21), ("Medium", 28), ("Dark", 11)];

/// The most UTF-16 code units the name of a column has.
const MAX_COLUMN_NAME: usize = 255;

/// An `addTable` op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct TableOp {
    pub(in super::super) name: String,
    /// The top-left cell of the header row, which is not in the last row of a
    /// sheet.
    pub(in super::super) at: CellRef,
    /// The names of the columns from the column of `at`, one or more, none
    /// past the last column of a sheet.
    pub(in super::super) columns: Vec<String>,
    /// The last row the op gives, below the header row; `None` when the op
    /// leaves it out.
    pub(in super::super) last_row: Option<u32>,
    /// The name of a table style built into Excel, or none.
    pub(in super::super) style: Option<String>,
    pub(in super::super) filter_buttons: bool,
}

impl TableOp {
    /// The cells of the header row with the names of their columns, from the
    /// left.
    pub(in super::super) fn header_cells(&self) -> impl Iterator<Item = (CellRef, &str)> {
        let cells = (self.at.column()..).map_while(|column| CellRef::new(column, self.at.row()));
        cells.zip(self.columns.iter().map(String::as_str))
    }

    /// The range of the header row.
    pub(in super::super) fn header(&self) -> CellRange {
        let last = self.header_cells().last();
        CellRange::new(self.at, last.map_or(self.at, |(cell, _)| cell))
    }

    /// The range of the table: to `lastRow`, or, when the op leaves it out, to
    /// `sheet_last`, the last row of the sheet, and never to a row above the
    /// one below the header.
    pub(in super::super) fn range(&self, sheet_last: u32) -> CellRange {
        let header = self.header().last();
        let last = self.last_row.unwrap_or(sheet_last).max(header.row() + 1);
        let corner = CellRef::new(header.column(), last);
        CellRange::new(self.at, corner.unwrap_or(header))
    }
}

/// `addTable`.
pub(super) fn add(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let name = text(root, "name")?.to_owned();
    let at = at(root)?;
    Ok(ContentOp::AddTable(TableOp {
        name,
        at,
        columns: columns(root, at)?,
        last_row: last_row(root, at)?,
        style: style(root)?,
        filter_buttons: root.boolean("filterButtons")?.unwrap_or(true),
    }))
}

/// The cell `at`, with a row below it.
fn at(root: &Object<'_>) -> Result<CellRef, OpFault> {
    let pointer = root.child("at");
    let at = CellRef::parse(text(root, "at")?)
        .map_err(|_| OpFault::at(OpReason::NotCellReference, &pointer, ""))?;
    if at.row() == CellRef::MAX_ROW {
        let hint = format!("1 to {}", CellRef::MAX_ROW - 1);
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, &hint));
    }
    Ok(at)
}

/// The names of `columns`: as many as fit from the column of `at`, each a
/// name Excel takes and none that of an earlier one, letter case aside.
fn columns(root: &Object<'_>, at: CellRef) -> Result<Vec<String>, OpFault> {
    let pointer = root.child("columns");
    let given = root.need("columns", root.get("columns"))?;
    let given =
        (given.as_array()).ok_or_else(|| OpFault::at(OpReason::WrongType, &pointer, "an array"))?;
    let room = usize::from(CellRef::MAX_COLUMN - at.column()) + 1;
    if !(1..=room).contains(&given.len()) {
        let hint = format!("1 to {room}");
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, &hint));
    }
    let mut taken = HashMap::new();
    let mut names = Vec::with_capacity(given.len());
    for (index, value) in given.iter().enumerate() {
        let name = column(value, &format!("{pointer}/{index}"), &mut taken)?;
        names.push(name.to_owned());
    }
    Ok(names)
}

/// The name of the column at `pointer`, whose JSON is `value`. `taken` holds
/// the names of the columns before it by their form in lower case, and takes
/// it in.
fn column<'v>(
    value: &'v Value,
    pointer: &str,
    taken: &mut HashMap<String, &'v str>,
) -> Result<&'v str, OpFault> {
    let fault = |reason, hint: &str| Err(OpFault::at(reason, pointer, hint));
    let Some(name) = value.as_str() else {
        return fault(OpReason::WrongType, "a string");
    };
    if !(1..=MAX_COLUMN_NAME).contains(&name.encode_utf16().count()) {
        let hint = format!("1 to {MAX_COLUMN_NAME} UTF-16 code units");
        return fault(OpReason::OutOfRange, &hint);
    }
    if name.chars().any(|c| c.is_control() || !is_xml_char(c)) {
        return fault(OpReason::OutOfRange, "no control characters");
    }
    match taken.insert(name.to_lowercase(), name) {
        Some(earlier) => fault(OpReason::ColumnNameTaken, earlier),
        None => Ok(name),
    }
}

/// `lastRow`: a row below the header row, which is the row of `at`.
fn last_row(root: &Object<'_>, at: CellRef) -> Result<Option<u32>, OpFault> {
    let rows = at.row() + 1..=CellRef::MAX_ROW;
    let Some(row) = root.whole("lastRow")? else {
        return Ok(None);
    };
    let row = u32::try_from(row).ok().filter(|row| rows.contains(row));
    let hint = format!("{} to {}", rows.start(), rows.end());
    let fault = || OpFault::at(OpReason::OutOfRange, &root.child("lastRow"), &hint);
    row.map(Some).ok_or_else(fault)
}

/// `tableStyle`: the name of a style built into Excel, spelled as Excel
/// spells it, or `null` for no style.
fn style(root: &Object<'_>) -> Result<Option<String>, OpFault> {
    let fault = |reason, hint| Err(OpFault::at(reason, &root.child("tableStyle"), hint));
    match root.get("tableStyle") {
        None => Ok(Some(DEFAULT_STYLE.to_owned())),
        Some(Value::Null) => Ok(None),
        Some(Value::String(name)) if is_built_in(name) => Ok(Some(name.clone())),
        Some(Value::String(_)) => fault(OpReason::UnknownValue, ""),
        Some(_) => fault(OpReason::WrongType, "a string or null"),
    }
}

/// Whether `name` is the name of a table style built into Excel.
fn is_built_in(name: &str) -> bool {
    (BUILT_IN_STYLES.iter())
        .any(|(family, most)| (1..=*most).any(|n| name == format!("TableStyle{family}{n}")))
}

#[cfg(test)]
mod tests;
