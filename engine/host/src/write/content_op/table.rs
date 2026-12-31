//! `addTable`: the name, the header cell, the columns, the last row, the style
//! and the filter buttons of a table added to a sheet.

use super::{ContentOp, text};
use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use std::collections::HashMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_xml::is_xml_char;

/// The keys an `addTable` op takes.
pub(in crate::write) const ADD_TABLE_KEYS: &[&str] = &[
    "op",
    "sheet",
    "name",
    "at",
    "columns",
    "lastRow",
    "tableStyle",
    "filterButtons",
];

/// The style of a table whose op leaves out `tableStyle`.
const DEFAULT_STYLE: &str = "TableStyleMedium2";

/// The table styles built into Excel: the start of their names and how many
/// there are, each named by the start and its number from 1.
const STYLES: [(&str, u32); 3] = [
    ("TableStyleLight", 21),
    ("TableStyleMedium", 28),
    ("TableStyleDark", 11),
];

/// The most UTF-16 code units of the name of a column.
const MAX_COLUMN_NAME: usize = 255;

/// The table an `addTable` op adds.
pub(in crate::write) struct AddTable {
    /// The name formulas call it by.
    pub(in crate::write) name: String,
    /// The cell of the header of its first column. A row of the sheet follows
    /// its row.
    pub(in crate::write) at: CellRef,
    /// The names of its columns, from the left: at least one, and no more than
    /// the sheet has columns from that of `at`.
    pub(in crate::write) columns: Vec<String>,
    /// Its last row, after the row of the header; `None` for the last row of
    /// the sheet when the session saves.
    pub(in crate::write) last_row: Option<u32>,
    /// The name of its style; `None` for no style.
    pub(in crate::write) style: Option<String>,
    /// Whether the header cells show the buttons of a filter.
    pub(in crate::write) filter_buttons: bool,
}

impl AddTable {
    /// The cells of the header, each with the name of its column.
    pub(in crate::write) fn header_cells(&self) -> impl Iterator<Item = (CellRef, &str)> {
        let row = self.at.row();
        (self.at.column()..)
            .zip(&self.columns)
            .filter_map(move |(column, name)| Some((CellRef::new(column, row)?, name.as_str())))
    }

    /// The range of the header.
    pub(in crate::write) fn header(&self) -> CellRange {
        let last = self.header_cells().last();
        CellRange::new(self.at, last.map_or(self.at, |(cell, _)| cell))
    }
}

/// `addTable`: `name`, `at`, `columns`, `lastRow`, `tableStyle` and
/// `filterButtons`, checked in this order.
pub(super) fn read(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let name = text(root, "name")?.to_owned();
    let at = at(root)?;
    let table = AddTable {
        name,
        at,
        columns: columns(root, at)?,
        last_row: last_row(root, at)?,
        style: style(root)?,
        filter_buttons: root.boolean("filterButtons")?.unwrap_or(true),
    };
    Ok(ContentOp::AddTable(table))
}

/// The cell `at`, which is not in the last row of a sheet: a table has a row
/// after its header.
fn at(root: &Object<'_>) -> Result<CellRef, OpFault> {
    let pointer = root.child("at");
    let at = CellRef::parse(text(root, "at")?)
        .map_err(|_| OpFault::at(OpReason::NotCellReference, &pointer, ""))?;
    if at.row() == CellRef::MAX_ROW {
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, "1 to 1048575"));
    }
    Ok(at)
}

/// The names `columns` of a table whose first column is that of `at`: the
/// number of them is checked first, then each name from the first.
fn columns(root: &Object<'_>, at: CellRef) -> Result<Vec<String>, OpFault> {
    let pointer = root.child("columns");
    let given = root.need("columns", root.get("columns"))?;
    let given =
        (given.as_array()).ok_or_else(|| OpFault::at(OpReason::WrongType, &pointer, "an array"))?;
    let most = usize::from(CellRef::MAX_COLUMN - at.column()) + 1;
    if !(1..=most).contains(&given.len()) {
        let hint = format!("1 to {most}");
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, &hint));
    }
    let mut taken: HashMap<String, &str> = HashMap::new();
    let mut names = Vec::with_capacity(given.len());
    for (index, value) in given.iter().enumerate() {
        let pointer = format!("{pointer}/{index}");
        let name = column(value, &pointer)?;
        if let Some(earlier) = taken.insert(name.to_lowercase(), name) {
            return Err(OpFault::at(OpReason::ColumnNameTaken, &pointer, earlier));
        }
        names.push(name.to_owned());
    }
    Ok(names)
}

/// The name of a column that `value`, at `pointer` of the op, is.
fn column<'v>(value: &'v Value, pointer: &str) -> Result<&'v str, OpFault> {
    let name =
        (value.as_str()).ok_or_else(|| OpFault::at(OpReason::WrongType, pointer, "a string"))?;
    if !(1..=MAX_COLUMN_NAME).contains(&name.encode_utf16().count()) {
        let hint = "1 to 255 UTF-16 code units";
        return Err(OpFault::at(OpReason::OutOfRange, pointer, hint));
    }
    if name.chars().any(|c| c.is_control() || !is_xml_char(c)) {
        let hint = "no control characters";
        return Err(OpFault::at(OpReason::OutOfRange, pointer, hint));
    }
    Ok(name)
}

/// The `lastRow` of a table whose header is in the row of `at`, when the op
/// gives one: a row after the header.
fn last_row(root: &Object<'_>, at: CellRef) -> Result<Option<u32>, OpFault> {
    let Some(given) = root.whole("lastRow")? else {
        return Ok(None);
    };
    let first = at.row() + 1;
    let row = u32::try_from(given).ok();
    match row.filter(|row| (first..=CellRef::MAX_ROW).contains(row)) {
        Some(row) => Ok(Some(row)),
        None => {
            let (pointer, hint) = (root.child("lastRow"), format!("{first} to 1048576"));
            Err(OpFault::at(OpReason::OutOfRange, &pointer, &hint))
        }
    }
}

/// The `tableStyle`: the name of a style built into Excel, `null` for no
/// style, or, when it is left out, the style Excel gives a new table.
fn style(root: &Object<'_>) -> Result<Option<String>, OpFault> {
    let pointer = root.child("tableStyle");
    match root.get("tableStyle") {
        None => Ok(Some(DEFAULT_STYLE.to_owned())),
        Some(Value::Null) => Ok(None),
        Some(Value::String(name)) if is_style(name) => Ok(Some(name.clone())),
        Some(Value::String(_)) => Err(OpFault::at(OpReason::UnknownValue, &pointer, "")),
        Some(_) => {
            let hint = "a string or null";
            Err(OpFault::at(OpReason::WrongType, &pointer, hint))
        }
    }
}

/// Whether `name` is the name of a table style built into Excel, letter case
/// included.
fn is_style(name: &str) -> bool {
    let named = |(start, count): &(&str, u32)| {
        name.strip_prefix(start)
            .is_some_and(|number| (1..=*count).any(|n| n.to_string() == number))
    };
    STYLES.iter().any(named)
}
