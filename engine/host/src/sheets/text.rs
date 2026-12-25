//! [`SheetListText`]: the sheet list as text, for a person. Not a contract:
//! it may change.

use super::{ListedSheet, SheetList};
use crate::report::Counts;
use crate::text::DiagnosticsText;
use crate::value::{Escape, write_escaped};
use crate::view::View;
use std::fmt;

/// The view of a sheet list as text: a Markdown table with a row for each
/// sheet, the diagnostics as [`DiagnosticsText`] writes them, and a last line
/// of the number of sheets, the counts of the diagnostics listed and whether
/// the view is `ok`.
///
/// ```text
/// | index | name | kind | state |
/// | --- | --- | --- | --- |
/// | 0 | Data | worksheet | visible |
/// | 1 | Calc | worksheet | hidden |
/// 2 sheets, 0 errors, 0 warnings, 0 notices — ok
/// ```
///
/// A name is written as the view holds it (see [`SheetList`]), with `|`
/// written `\|`. When the view has an `error`, the table is replaced by
/// `could not read: <message>`.
#[derive(Debug, Clone, Copy)]
pub struct SheetListText<'a>(pub &'a View<SheetList>);

impl fmt::Display for SheetListText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let view = self.0;
        let sheets = &view.content.sheets;
        match &view.error {
            Some(error) => writeln!(f, "could not read: {}", error.message)?,
            None => table(f, sheets)?,
        }
        if !view.diagnostics.is_empty() {
            writeln!(f)?;
            write!(f, "{}", DiagnosticsText(&view.diagnostics))?;
        }
        let count = sheets.len();
        let noun = if count == 1 { "sheet" } else { "sheets" };
        let verdict = if view.ok { "ok" } else { "not ok" };
        let counts = Counts::tally(&view.diagnostics);
        writeln!(f, "{count} {noun}, {counts} — {verdict}")
    }
}

/// The heading of the table and a row for each of `sheets`.
fn table(f: &mut fmt::Formatter<'_>, sheets: &[ListedSheet]) -> fmt::Result {
    writeln!(f, "| index | name | kind | state |")?;
    writeln!(f, "| --- | --- | --- | --- |")?;
    for sheet in sheets {
        write!(f, "| {} | ", sheet.index)?;
        write_escaped(f, &sheet.name, Escape::Table)?;
        writeln!(f, " | {} | {} |", sheet.kind, sheet.state)?;
    }
    Ok(())
}
