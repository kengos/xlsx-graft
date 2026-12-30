//! xlsx-graft CLI: the engine on the command line.
//!
//! A thin host over [`xlsx_graft_core`] and [`xlsx_graft_read`], like the C
//! ABI and the MCP server. `main.rs` parses [`Cli`]
//! ([`Cli::try_parse_args`]), hands it to [`run`] and exits with the
//! [`exit_status`] of what it returns; everything testable lives here.
//! There are `--version` and the `sheets`, `defined-names`, `read`, `verify`,
//! `tree`, `describe-sheet`, `describe-function`, `write` and `reference`
//! commands.
//!
//! Every command's output is printed as text or as JSON by `--format`:
//! `--version` through [`emit`], one value; `sheets` one value too
//! ([`SheetsArgs`]); `read` a line at a time as it reads ([`ReadArgs`]).
//! The JSON is a contract: its keys and their types do not change once
//! released, so a script can read them without parsing the text.
//! `verify` prints its result whatever happened, a file it could not read
//! and a fault of the policy or the rules included (see [`VerifyArgs`]);
//! `tree`, `describe-sheet` and `defined-names` do too, a file or a sheet
//! they could not read being their view's `error` (see [`TreeArgs`],
//! [`DescribeSheetArgs`], [`DefinedNamesArgs`]), except that
//! `describe-sheet` prints no view for a range, a number of rows or a number
//! of columns the host does not take (exit 2).
//! `describe-function` prints its description for every name, one the
//! compatibility table does not list included, and exits 0 (see
//! [`DescribeFunctionArgs`]).
//! `write` runs a write session over the ops it reads from the standard
//! input, and prints its result whatever happened, as `verify` does (see
//! [`WriteArgs`]).
//! `reference` lists the reference pages compiled into the binary or prints
//! one, and exits 2 for a name that is no page's (see [`ReferenceArgs`]).
//! The help is not a command's output: it is text whatever
//! `--format` says, as clap's own `-h` / `--help` are.

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand};
use std::ffi::OsString;
use std::io::{self, BufRead, Write};

mod defined_names;
mod describe_function;
mod describe_sheet;
mod error;
mod format;
mod read;
mod reference;
mod sheets;
mod text;
mod tree;
mod verify;
mod version;
mod view;
mod workbook;
mod write;

pub use defined_names::DefinedNamesArgs;
pub use describe_function::DescribeFunctionArgs;
pub use describe_sheet::DescribeSheetArgs;
pub use error::CliError;
pub use format::{Format, Report, emit};
pub use read::ReadArgs;
pub use reference::ReferenceArgs;
pub use sheets::SheetsArgs;
pub use tree::TreeArgs;
pub use verify::VerifyArgs;
pub use version::VersionReport;
pub use write::WriteArgs;

/// The command line.
#[derive(Debug, Parser)]
// clap's own `--version` prints from inside the parser and never sees
// `--format`; the flag below goes through `emit` like every command's output.
// clap adds its own only when `version` is set on the command, so this
// disable is a guard against that being added later.
#[command(
    name = "xlsx-graft",
    about = "Read, verify, create and edit xlsx workbooks",
    disable_version_flag = true
)]
pub struct Cli {
    /// Print the engine version.
    #[arg(short = 'V', long)]
    version: bool,
    /// How to print the output. json keeps its keys and their types stable.
    // global: a subcommand takes it too, before or after its name.
    #[arg(long, value_enum, global = true, default_value = "text")]
    format: Format,
    #[command(subcommand)]
    command: Option<Command>,
}

impl Cli {
    /// Parses `args`, the program's name first, as clap does, and refuses
    /// `--version` beside a command, which it would not print.
    /// `args_conflicts_with_subcommands` would refuse `--format` before the
    /// command's name too.
    ///
    /// # Errors
    ///
    /// The usage error, which exits 2.
    pub fn try_parse_args<I, T>(args: I) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let cli = Self::try_parse_from(args)?;
        if cli.version && cli.command.is_some() {
            let message = "the argument '--version' cannot be used with a command";
            return Err(Self::command().error(ErrorKind::ArgumentConflict, message));
        }
        Ok(cli)
    }
}

/// A command.
#[derive(Debug, Subcommand)]
enum Command {
    /// List a workbook's sheets: index, name, kind and state.
    #[command(long_about = sheets::LONG_ABOUT, after_long_help = sheets::AFTER_LONG_HELP)]
    Sheets(SheetsArgs),
    /// List a workbook's defined names, with their scopes and formulas.
    #[command(
        name = "defined-names",
        long_about = defined_names::LONG_ABOUT,
        after_long_help = defined_names::AFTER_LONG_HELP
    )]
    DefinedNames(DefinedNamesArgs),
    /// Print a sheet's rows, one line each, as they are read.
    #[command(long_about = read::LONG_ABOUT, after_long_help = read::AFTER_LONG_HELP)]
    Read(ReadArgs),
    /// Check a workbook against the host's policy and the caller's rules.
    #[command(long_about = verify::LONG_ABOUT, after_long_help = verify::AFTER_LONG_HELP)]
    Verify(VerifyArgs),
    /// List a workbook's parts and the relationships between them, as a tree.
    #[command(long_about = tree::LONG_ABOUT, after_long_help = tree::AFTER_LONG_HELP)]
    Tree(TreeArgs),
    /// Show the cells of one sheet, as a table of the first rows and columns.
    #[command(
        name = "describe-sheet",
        long_about = describe_sheet::LONG_ABOUT,
        after_long_help = describe_sheet::AFTER_LONG_HELP
    )]
    DescribeSheet(DescribeSheetArgs),
    /// Look a function up in the compatibility table: who supports it, from which version.
    #[command(
        name = "describe-function",
        long_about = describe_function::LONG_ABOUT,
        after_long_help = describe_function::AFTER_LONG_HELP
    )]
    DescribeFunction(DescribeFunctionArgs),
    /// Write a workbook: create one or change one, by the ops on the standard input.
    #[command(long_about = write::LONG_ABOUT, after_long_help = write::AFTER_LONG_HELP)]
    Write(WriteArgs),
    /// Print the reference pages compiled into the binary, or list them.
    #[command(long_about = reference::LONG_ABOUT, after_long_help = reference::AFTER_LONG_HELP)]
    Reference(ReferenceArgs),
}

/// How a run that printed what it had to ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It did what was asked: exit 0.
    Success,
    /// It printed why it did not: exit 1.
    Failure,
    /// The policy or the rules it was given were not valid (`verify`), or
    /// the range, the number of rows or the number of columns it was given
    /// were not valid (`describe-sheet`), and it printed why: exit 2, as for
    /// a command line clap refuses.
    Invalid,
}

/// Runs the parsed command line, reading what a command takes from the
/// standard input from `input`, writing its output to `out` and, in
/// text, what went wrong to `err`.
///
/// With nothing to do (no flag, no subcommand) it prints the help, as text
/// even under `--format json`.
///
/// # Errors
///
/// [`CliError`] when the workbook cannot be opened or read on the host, or
/// the output cannot be serialized or written.
pub fn run(
    cli: &Cli,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, CliError> {
    let outcome = match &cli.command {
        Some(Command::Sheets(args)) => sheets::run(args, cli.format, out, err)?,
        Some(Command::DefinedNames(args)) => defined_names::run(args, cli.format, out, err)?,
        Some(Command::Read(args)) => read::run(args, cli.format, out, err)?,
        Some(Command::Verify(args)) => verify::run(args, cli.format, out)?,
        Some(Command::Tree(args)) => tree::run(args, cli.format, out)?,
        Some(Command::DescribeSheet(args)) => describe_sheet::run(args, cli.format, out, err)?,
        Some(Command::DescribeFunction(args)) => describe_function::run(args, cli.format, out)?,
        Some(Command::Write(args)) => write::run(args, cli.format, input, out)?,
        Some(Command::Reference(args)) => reference::run(args, cli.format, out)?,
        None if cli.version => {
            emit(cli.format, &VersionReport::current(), out)?;
            Outcome::Success
        }
        None => {
            write!(out, "{}", Cli::command().render_long_help()).map_err(CliError::Write)?;
            Outcome::Success
        }
    };
    out.flush().map_err(CliError::Write)?;
    Ok(outcome)
}

/// The exit status of a run that ended in `result`, writing an error's
/// reason to `err`: 0 for [`Outcome::Success`], 1 for a failure, 2 for
/// [`Outcome::Invalid`].
///
/// A closed stdout (a pipe whose reader has gone, as `| head` leaves it)
/// is 0, with nothing written: whoever closed it has what they wanted, and
/// the run stopped at the write that found it gone.
pub fn exit_status(result: Result<Outcome, CliError>, err: &mut dyn Write) -> u8 {
    match result {
        Ok(Outcome::Success) => 0,
        Ok(Outcome::Failure) => 1,
        Ok(Outcome::Invalid) => 2,
        Err(CliError::Write(e)) if e.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(e) => {
            // Not eprintln!: it panics when stderr refuses the write too (a
            // closed pipe, a full disk), and the status already carries
            // the failure.
            let _ = writeln!(err, "xlsx-graft: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests;
