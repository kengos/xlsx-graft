//! `defined-names`: the defined names of a workbook, through
//! `xlsx_graft_host`, the view the MCP server's `defined_names` gives, with
//! each name and scope exact. The long help in `help.rs` says what each
//! format prints.
//!
//! Like `tree`, `defined-names` prints its view whatever happened: a file
//! that cannot be read is the view's `error`.

mod help;

use crate::text::problems;
use crate::view::outcome;
use crate::{CliError, Format, Outcome, Report, emit};
use clap::Args;
pub(crate) use help::{AFTER_LONG_HELP, LONG_ABOUT};
use std::io::{self, Write};
use std::path::PathBuf;
use xlsx_graft_host::{
    DefinedNames, DefinedNamesRequest, Escape, HostLimits, ListedName, NameText, View,
    defined_names_path, write_escaped,
};

/// The arguments of `defined-names`.
#[derive(Debug, Args)]
pub struct DefinedNamesArgs {
    /// The workbook whose defined names to list.
    path: PathBuf,
    /// List only the definitions of this name, without regard to letter case.
    #[arg(long)]
    name: Option<String>,
}

/// Lists the defined names of the workbook `args` names, printing in
/// `format` the view to `out` and, in text, the problems to `err`.
pub(crate) fn run(
    args: &DefinedNamesArgs,
    format: Format,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, CliError> {
    let request = DefinedNamesRequest {
        name: args.name.as_deref(),
        text: NameText::Exact,
    };
    let view = defined_names_path(&args.path, &request, &HostLimits::default());
    emit(format, &view, out)?;
    if format == Format::Text {
        out.flush().map_err(CliError::Write)?;
        let error = view.error.as_ref().map(|error| &error.message as _);
        problems(err, &view.diagnostics, error);
        if view.content.truncated {
            // A closed stderr is passed over, as `problems` passes it over.
            let _ = writeln!(err, "xlsx-graft: More defined names were left out.");
        }
    }
    Ok(outcome(&view))
}

/// In text, the lines of the definitions alone, so that a script can count
/// them; `run` writes the rest to stderr.
impl Report for View<DefinedNames> {
    fn write_text(&self, out: &mut dyn Write) -> io::Result<()> {
        (self.content.defined_names.iter())
            .try_for_each(|listed| out.write_all(line(listed).as_bytes()))
    }
}

/// The line of one definition: its name, `sheetIndex` or `-`, formula or the
/// reason the formula is left out, and `hidden` or `visible`, separated by
/// tabs.
fn line(listed: &ListedName) -> String {
    let mut line = String::new();
    // Writing to a String does not fail.
    let _ = write_escaped(&mut line, &listed.name, Escape::Line);
    let sheet = (listed.sheet_index).map_or_else(|| "-".to_owned(), |index| index.to_string());
    line.push('\t');
    line.push_str(&sheet);
    line.push('\t');
    let _ = listed.formula.write_text(&mut line, Escape::Line);
    line.push_str(if listed.hidden {
        "\thidden\n"
    } else {
        "\tvisible\n"
    });
    line
}
