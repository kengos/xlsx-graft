//! [`DefinedNames`]: the defined names of a workbook, in the order its
//! workbook part lists them, what the `defined-names` view shows, and the
//! JSON a host writes it as.
//!
//! ```json
//! {
//!   "ok": true, "error": null, "diagnostics": [],
//!   "definedNames": [
//!     { "name": "Rate", "scope": null, "sheetIndex": null,
//!       "formula": "Data!$A$1", "hidden": false }
//!   ],
//!   "truncated": false
//! }
//! ```
//!
//! After `ok`, `error` and `diagnostics` ([`View`](crate::View)), the keys
//! and their types are the contract; a key may be added, never renamed or
//! retyped.
//!
//! - `definedNames` is empty when the workbook could not be read; `error`
//!   then says so (`workbook_unreadable`, or `io`).
//! - `name` is the definition's name. `scope` is the name of the sheet the
//!   definition applies to, and `sheetIndex` the definition's
//!   `localSheetId`. A definition of the whole workbook has both null; a
//!   `localSheetId` that no sheet of the list has gives a null `scope` and
//!   the number.
//! - With [`NameText::Quoted`], a `name` or a `scope` that an
//!   [`Echo`](xlsx_graft_diagnostics::Echo) would change is written as the
//!   `Echo` of it, and `nameTidied` or `scopeTidied` is there, as `true`.
//! - `formula` or `formulaOmitted`, never both, as [`StatedFormula`] says.
//! - `hidden` is whether the definition is hidden.
//! - `truncated` is whether a definition was left out: past 10,000
//!   definitions, past 1,000,000 characters of formulas returned or of
//!   scopes returned, or because it has a name longer than 255 UTF-16 code
//!   units, a `localSheetId` that is not a whole number from 0 to 4294967295,
//!   or an element inside it.

mod collect;
mod text;

use crate::formula::StatedFormula;
use crate::open::{failed, open_book, open_regular, unreadable};
use crate::policy::limits::HostLimits;
use crate::view::View;
use serde::Serialize;
use std::io::{Read, Seek};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::TempFiles;

pub use text::DefinedNamesText;

/// The defined names of a workbook.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinedNames {
    /// The definitions listed, in the order of the workbook part.
    pub defined_names: Vec<ListedName>,
    /// Whether a definition was left out.
    pub truncated: bool,
}

/// One definition of a [`DefinedNames`].
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedName {
    /// Its name, exact unless `name_tidied`.
    pub name: String,
    /// Whether `name` differs from the definition's name. Written only when
    /// true.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub name_tidied: bool,
    /// The name of the sheet it applies to, exact unless `scope_tidied`.
    pub scope: Option<String>,
    /// Whether `scope` differs from the sheet's name. Written only when
    /// true.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scope_tidied: bool,
    /// Its `localSheetId`; `None` for a name of the whole workbook.
    pub sheet_index: Option<u32>,
    /// Its formula, or why the formula is left out.
    #[serde(flatten)]
    pub formula: StatedFormula,
    /// Whether it is hidden.
    pub hidden: bool,
}

/// How a view writes the names of the workbook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameText {
    /// As the workbook holds them.
    Exact,
    /// As a result quotes them: tidied by an
    /// [`Echo`](xlsx_graft_diagnostics::Echo), and marked when that changes
    /// them.
    Quoted,
}

/// What [`defined_names`] is asked.
#[derive(Debug, Clone, Copy)]
pub struct DefinedNamesRequest<'a> {
    /// Lists only the definitions of this name, without regard to letter
    /// case. The argument and each name are compared as `text` writes a
    /// name.
    pub name: Option<&'a str>,
    /// How names and scopes are written.
    pub text: NameText,
}

/// The defined names of the workbook `reader` holds that `request` asks for,
/// under `limits`.
///
/// A workbook that cannot be read gives the diagnostics, an empty list and an
/// `error` (`workbook_unreadable`); an I/O error of `reader`, or of the
/// temporary file a large shared strings table moves to, is the view's
/// `error` (`io`). The workbook part is read a second time for the names:
/// when that read fails, the view lists no name and has the same `error`.
pub fn defined_names<R: Read + Seek>(
    reader: R,
    request: &DefinedNamesRequest<'_>,
    limits: &HostLimits,
) -> View<DefinedNames> {
    let mut diagnostics = Diagnostics::with_limit(limits.max_diagnostics);
    let read =
        open_book(reader, limits, &mut TempFiles::new(), &mut diagnostics).and_then(|book| {
            let mut collector = collect::Collector::new(request, book.sheets());
            let read = book.defined_names(
                limits.verify.max_formula_bytes,
                &mut diagnostics,
                &mut |defined| collector.take(defined),
            );
            match read {
                Ok(true) => Ok(collector.finish()),
                Ok(false) => Err(unreadable()),
                Err(error) => Err(failed(error)),
            }
        });
    match read {
        Ok(names) => View::finished(names, diagnostics, None),
        Err(failure) => View::finished(DefinedNames::default(), diagnostics, Some(failure)),
    }
}

/// [`defined_names`] of the workbook at `path`. A file that cannot be opened,
/// and a path that is not a regular file, are the view's `error` (`io`), as
/// for [`verify_path`](crate::verify_path).
pub fn defined_names_path(
    path: &Path,
    request: &DefinedNamesRequest<'_>,
    limits: &HostLimits,
) -> View<DefinedNames> {
    match open_regular(path) {
        Ok(reader) => defined_names(reader, request, limits),
        Err(failure) => View::finished(DefinedNames::default(), Diagnostics::new(), Some(failure)),
    }
}

#[cfg(test)]
mod tests;
