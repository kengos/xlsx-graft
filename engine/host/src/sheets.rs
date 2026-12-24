//! [`SheetList`]: the sheets of a workbook, in the order its workbook part
//! lists them, hidden sheets and every kind included, and the JSON a host
//! writes each of them as.
//!
//! ```json
//! {
//!   "sheets": [
//!     { "index": 0, "name": "Sheet1", "kind": "worksheet", "state": "visible" }
//!   ]
//! }
//! ```
//!
//! The keys and their types are the contract; a key may be added, never
//! renamed or retyped.
//!
//! - `index` is the sheet's index in the workbook's list, from 0.
//! - `name` is the sheet's name.
//! - `kind` is `worksheet`, `chartsheet`, `dialogsheet`, `macrosheet`, or
//!   `unknown` when the sheet's part is not known.
//! - `state` is `visible`, `hidden` or `veryHidden`.

pub(crate) mod label;

use serde::Serialize;
use xlsx_graft_read::Sheet;

/// The sheets of a workbook.
#[derive(Debug, Default, Serialize)]
pub struct SheetList {
    /// The sheets, in the order the workbook part lists them.
    pub sheets: Vec<ListedSheet>,
}

/// One sheet of a [`SheetList`].
#[derive(Debug, Serialize)]
pub struct ListedSheet {
    /// Its index in the workbook's list, from 0.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// `worksheet`, `chartsheet`, `dialogsheet`, `macrosheet`, or `unknown`
    /// when its part is not known.
    pub kind: &'static str,
    /// `visible`, `hidden` or `veryHidden`.
    pub state: &'static str,
}

impl SheetList {
    /// The list of `sheets`, each with its position in the slice as its
    /// index.
    #[must_use]
    pub fn of(sheets: &[Sheet]) -> Self {
        let sheets = (sheets.iter().enumerate())
            .map(|(index, sheet)| ListedSheet {
                index,
                name: sheet.name().to_owned(),
                kind: label::kind(sheet),
                state: label::state(sheet),
            })
            .collect();
        Self { sheets }
    }
}
