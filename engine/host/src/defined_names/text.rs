//! [`DefinedNamesText`]: the defined names as text, for a person. Not a
//! contract: it may change.

use super::{DefinedNames, ListedName};
use crate::report::Counts;
use crate::text::DiagnosticsText;
use crate::value::{Escape, write_escaped};
use crate::view::View;
use std::fmt;

/// The view of the defined names as text: a Markdown table with a row for
/// each definition, a line saying that definitions were left out when
/// `truncated` is true, the diagnostics as [`DiagnosticsText`] writes them,
/// and a last line of the number of definitions, the counts of the
/// diagnostics listed and whether the view is `ok`.
///
/// ```text
/// | name | sheetIndex | formula | state |
/// | --- | --- | --- | --- |
/// | Rate | - | =Data!$A$1 | visible |
/// | Long | 1 | (tooLong) | hidden |
/// More defined names were left out.
/// 2 defined names, 0 errors, 0 warnings, 0 notices — ok
/// ```
///
/// A name is written as the view holds it, and a formula as
/// [`StatedFormula::write_text`](crate::StatedFormula::write_text) writes it,
/// each with `|` written `\|`. When the view has an `error`, the table is
/// replaced by `could not read: <message>`.
#[derive(Debug, Clone, Copy)]
pub struct DefinedNamesText<'a>(pub &'a View<DefinedNames>);

impl fmt::Display for DefinedNamesText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let view = self.0;
        let content = &view.content;
        match &view.error {
            Some(error) => writeln!(f, "could not read: {}", error.message)?,
            None => table(f, &content.defined_names)?,
        }
        if content.truncated {
            writeln!(f, "More defined names were left out.")?;
        }
        if !view.diagnostics.is_empty() {
            writeln!(f)?;
            write!(f, "{}", DiagnosticsText(&view.diagnostics))?;
        }
        let count = content.defined_names.len();
        let noun = if count == 1 { "name" } else { "names" };
        let verdict = if view.ok { "ok" } else { "not ok" };
        let counts = Counts::tally(&view.diagnostics);
        writeln!(f, "{count} defined {noun}, {counts} — {verdict}")
    }
}

/// The heading of the table and a row for each of `names`.
fn table(f: &mut fmt::Formatter<'_>, names: &[ListedName]) -> fmt::Result {
    writeln!(f, "| name | sheetIndex | formula | state |")?;
    writeln!(f, "| --- | --- | --- | --- |")?;
    for listed in names {
        f.write_str("| ")?;
        write_escaped(f, &listed.name, Escape::Table)?;
        match listed.sheet_index {
            Some(index) => write!(f, " | {index} | ")?,
            None => f.write_str(" | - | ")?,
        }
        listed.formula.write_text(f, Escape::Table)?;
        let state = if listed.hidden { "hidden" } else { "visible" };
        writeln!(f, " | {state} |")?;
    }
    Ok(())
}
