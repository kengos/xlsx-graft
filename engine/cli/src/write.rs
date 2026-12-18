//! `write`: runs a write session, the ops read from the standard input,
//! through `xlsx_graft_host`, the same session the C ABI runs. The long help
//! in `help.rs` says what each format prints.
//!
//! Like `verify`, `write` prints its result whatever happened: a policy file
//! that cannot be read is the result's `error`, a fault of the policy is its
//! diagnostics, and so is a fault of the ops. Only a command line clap
//! refuses, and a standard output that cannot be written, print no result.

mod help;
mod text;

use crate::{CliError, Format, Outcome, Report, emit};
use clap::Args;
pub(crate) use help::{AFTER_LONG_HELP, LONG_ABOUT};
use serde::{Serialize, Serializer};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use text::WriteText;
use xlsx_graft_host::{FailOn, Input, WriteReport, WriteSetup, read_setting, write_path};

/// The arguments of `write`.
#[derive(Debug, Args)]
pub struct WriteArgs {
    /// Where the workbook is written. The workbook written replaces the file
    /// at this path only when the session ends ok, and no file is written
    /// otherwise.
    #[arg(long, value_name = "FILE")]
    output: PathBuf,
    /// The host's policy: a JSON file of limits, forbidden functions and
    /// parts, `failOn` and `denyScheduled`, as for `verify`.
    #[arg(long, value_name = "FILE")]
    policy: Option<PathBuf>,
    /// The workbook to open; the ops' first op is then `open`. Without it
    /// the session creates a workbook, and the first op is `create`.
    input: Option<PathBuf>,
}

/// Runs the session `args` names over the ops `ops` holds, printing the
/// result in `format` to `out`.
pub(crate) fn run(
    args: &WriteArgs,
    format: Format,
    ops: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Outcome, CliError> {
    let (report, invalid) = session(args, ops);
    let written = Written {
        report: &report,
        output: &args.output,
    };
    emit(format, &written, out)?;
    Ok(outcome(&report, invalid))
}

/// The result, and whether the policy was not valid.
fn session(args: &WriteArgs, ops: &mut dyn BufRead) -> (WriteReport, bool) {
    let policy = match args
        .policy
        .as_deref()
        .map(|path| (path, read_setting(path)))
    {
        Some((path, Err(error))) => {
            let message = format!("the policy {} could not be read: {error}", path.display());
            return (WriteReport::io_failure(message, FailOn::default()), false);
        }
        Some((_, Ok(bytes))) => Some(bytes),
        None => None,
    };
    let policy = policy.as_deref().map_or(Input::Absent, Input::Bytes);
    match WriteSetup::read(policy) {
        Err(report) => (*report, true),
        Ok(mut setup) => {
            let report = write_path(setup.request(ops), args.input.as_deref(), &args.output);
            (report, false)
        }
    }
}

/// The exit: 2 when the policy was not valid, 0 when the result is ok and 1
/// when it is not. A fault of the rules of the session's first op is a fault
/// of the ops, so 1.
fn outcome(report: &WriteReport, invalid: bool) -> Outcome {
    if invalid {
        Outcome::Invalid
    } else if report.ok {
        Outcome::Success
    } else {
        Outcome::Failure
    }
}

/// The result of a session and the path it writes to: what is printed. The
/// JSON is the result alone; the text also says where the workbook went.
struct Written<'a> {
    report: &'a WriteReport,
    output: &'a Path,
}

impl Serialize for Written<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.report.serialize(serializer)
    }
}

impl Report for Written<'_> {
    fn write_text(&self, out: &mut dyn Write) -> io::Result<()> {
        write!(
            out,
            "{}",
            WriteText {
                report: self.report,
                output: self.output,
            }
        )
    }
}

#[cfg(test)]
mod tests;
