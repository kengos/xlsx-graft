//! [`SheetList`]: the sheets of a workbook, in the order its workbook part
//! lists them, hidden sheets and every kind included, what the `sheets` view
//! shows, and the JSON a host writes it as.
//!
//! ```json
//! {
//!   "ok": true, "error": null, "diagnostics": [],
//!   "sheets": [
//!     { "index": 0, "name": "Sheet1", "kind": "worksheet", "state": "visible" }
//!   ]
//! }
//! ```
//!
//! After `ok`, `error` and `diagnostics` ([`View`](crate::View)), the keys
//! and their types are the contract; a key may be added, never renamed or
//! retyped.
//!
//! - `sheets` is empty when the workbook could not be read; `error` then says
//!   so (`workbook_unreadable`, or `io`).
//! - `index` is the sheet's index in the workbook's list, from 0.
//! - `name` is the sheet's name. In the view ([`sheets`], [`sheets_path`])
//!   a name that an [`Echo`](xlsx_graft_diagnostics::Echo) would change is
//!   written as the `Echo` of it: control characters, bidirectional
//!   formatting characters, the line and paragraph separators and the tag
//!   characters removed, and cut to 200 characters with `…`. Every other
//!   name is exact. [`SheetList::of`] keeps every name exact.
//! - `nameTidied` is there, as `true`, only when `name` differs from the
//!   sheet's name. Such a `name` does not choose the sheet; `index` does.
//! - `kind` is `worksheet`, `chartsheet`, `dialogsheet`, `macrosheet`, or
//!   `unknown` when the sheet's part is not known.
//! - `state` is `visible`, `hidden` or `veryHidden`.

pub(crate) mod label;
mod text;

use crate::open::{open_book, open_regular};
use crate::policy::limits::HostLimits;
use crate::quoted::quoted;
use crate::view::View;
use serde::Serialize;
use std::io::{Read, Seek};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_read::Sheet;
use xlsx_graft_spool::TempFiles;

pub use text::SheetListText;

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
    /// Its name, exact unless `name_tidied`.
    pub name: String,
    /// Whether `name` differs from the sheet's name, as the view tidies a
    /// name. Written as `nameTidied`, only when true.
    #[serde(rename = "nameTidied", skip_serializing_if = "std::ops::Not::not")]
    pub name_tidied: bool,
    /// `worksheet`, `chartsheet`, `dialogsheet`, `macrosheet`, or `unknown`
    /// when its part is not known.
    pub kind: &'static str,
    /// `visible`, `hidden` or `veryHidden`.
    pub state: &'static str,
}

impl SheetList {
    /// The list of `sheets`, each with its position in the slice as its
    /// index and its exact name.
    #[must_use]
    pub fn of(sheets: &[Sheet]) -> Self {
        let sheets = (sheets.iter().enumerate())
            .map(|(index, sheet)| ListedSheet {
                index,
                name: sheet.name().to_owned(),
                name_tidied: false,
                kind: label::kind(sheet),
                state: label::state(sheet),
            })
            .collect();
        Self { sheets }
    }

    /// As [`of`](Self::of), with each name as a result quotes it, and
    /// `name_tidied` set on each sheet whose name differs from the
    /// workbook's.
    #[must_use]
    pub(crate) fn quoted(sheets: &[Sheet]) -> Self {
        let mut list = Self::of(sheets);
        for sheet in &mut list.sheets {
            (sheet.name, sheet.name_tidied) = quoted(&sheet.name);
        }
        list
    }
}

/// The list of the sheets of the workbook `reader` holds, under `limits`.
///
/// A workbook that cannot be read gives the diagnostics, an empty list and an
/// `error` (`workbook_unreadable`); an I/O error of `reader`, or of the
/// temporary file a large shared strings table moves to, is the view's
/// `error` (`io`).
pub fn sheets<R: Read + Seek>(reader: R, limits: &HostLimits) -> View<SheetList> {
    let mut diagnostics = Diagnostics::with_limit(limits.max_diagnostics);
    let opened = open_book(reader, limits, &mut TempFiles::new(), &mut diagnostics);
    match opened {
        Ok(book) => View::finished(SheetList::quoted(book.sheets()), diagnostics, None),
        Err(failure) => View::finished(SheetList::default(), diagnostics, Some(failure)),
    }
}

/// [`sheets`] of the workbook at `path`. A file that cannot be opened, and a
/// path that is not a regular file, are the view's `error` (`io`), as for
/// [`verify_path`](crate::verify_path).
pub fn sheets_path(path: &Path, limits: &HostLimits) -> View<SheetList> {
    match open_regular(path) {
        Ok(reader) => sheets(reader, limits),
        Err(failure) => View::finished(SheetList::default(), Diagnostics::new(), Some(failure)),
    }
}

#[cfg(test)]
mod tests;
