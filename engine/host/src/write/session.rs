//! [`Session`]: the ops of a write session read in order, each applied to the
//! workbook before the next is read, and the order the session takes
//! the ops in: the first op makes or opens the workbook, `save` ends the
//! session, and nothing but white space follows it.

use super::apply;
use super::book::Book;
use super::fields::OpFault;
use super::lines::{Line, Lines};
use super::op::{self, Properties};
use super::report::WriteReport;
use super::save::Check;
use super::spools::{Dest, split};
use super::stop::Stop;
use super::styles::Styles;
use super::{WriteLimits, WriteRequest};
use crate::Input;
use crate::failure::Failure;
use crate::policy::Policy;
use crate::prepare::{Options, Prepared, prepare};
use crate::report::FailOn;
use crate::walk::camel_case;
use serde_json::Value;
use std::io::{self, Cursor, Read, Seek};
use std::path::Path;
use xlsx_graft_diagnostics::{Diagnostics, Location, OpReason, Record};
use xlsx_graft_package::Package;
use xlsx_graft_spool::SpoolFactory;
use xlsx_graft_verify::Baseline;
use xlsx_graft_write::blank;
use xlsx_graft_write::sheet::SheetFormat;

/// What the input workbook is read through.
pub(super) trait ReadSeek: Read + Seek {}

impl<T: Read + Seek> ReadSeek for T {}

/// The input workbook, read.
pub(super) type Reader<'a> = Box<dyn ReadSeek + 'a>;

/// Opens the input workbook when the session's `open` op asks for it, under
/// the given options: its findings ([`Baseline`]) and the workbook read.
pub(super) type Opener<'a> = Box<dyn FnOnce(&Options) -> Result<(Baseline, Reader<'a>), Stop> + 'a>;

/// Where the workbook is written.
pub(super) enum Sink<'a> {
    /// A file, replaced only when the workbook is written whole.
    Path(&'a Path),
    /// Memory, with the `SpoolFactory` that holds the large parts.
    Bytes(&'a mut dyn SpoolFactory),
}

/// How a session ended.
pub(super) struct Done {
    /// The result.
    pub(super) report: WriteReport,
    /// The workbook, when the sink is memory and it was written.
    pub(super) bytes: Option<Vec<u8>>,
}

/// The workbook the first op made or opened.
enum Started<'a> {
    Created(Package<Cursor<Vec<u8>>>, Option<SheetFormat>, Check),
    Opened(Package<Reader<'a>>, Check),
}

/// A session being read.
pub(super) struct Session<'a> {
    lines: Lines<'a>,
    policy: &'a Policy,
    pub(super) limits: WriteLimits,
    pub(super) fail_on: FailOn,
    pub(super) diagnostics: Diagnostics,
    opened: bool,
    /// The styles the ops declared.
    pub(super) styles: Styles,
    /// The targets of the rules of the first op name an application other
    /// than Excel (`Targets::names_other_apps`).
    other_apps: bool,
    /// Gives the 16 random bytes of a protection's salt.
    salt: &'a mut dyn FnMut() -> io::Result<[u8; 16]>,
}

/// Runs the session `request` holds, over `input` when there is one, into
/// `sink`.
pub(super) fn run(request: WriteRequest<'_>, input: Option<Opener<'_>>, sink: Sink<'_>) -> Done {
    let WriteRequest {
        ops,
        policy,
        limits,
        salt,
    } = request;
    let session = Session {
        lines: Lines::new(ops, limits.max_line_bytes),
        policy,
        limits,
        fail_on: policy.fail_on().unwrap_or_default(),
        diagnostics: Diagnostics::new(),
        opened: false,
        styles: Styles::default(),
        other_apps: false,
        salt,
    };
    session.go(input, sink)
}

impl Session<'_> {
    fn go(mut self, input: Option<Opener<'_>>, sink: Sink<'_>) -> Done {
        let (spools, dest) = split(sink);
        match self.begin(input) {
            Ok(Started::Created(package, format, check)) => {
                let book = Book::new(package, true, format, self.other_apps, spools);
                self.close(book, dest, check)
            }
            Ok(Started::Opened(package, check)) => {
                let book = Book::new(package, false, None, self.other_apps, spools);
                self.close(book, dest, check)
            }
            Err(stop) => self.stopped(stop),
        }
    }

    /// Reads the first op, which makes or opens the workbook.
    fn begin<'i>(&mut self, input: Option<Opener<'i>>) -> Result<Started<'i>, Stop> {
        let Some(line) = self.next()? else {
            return Err(self.at_end(OpReason::MissingOpen));
        };
        let number = line.number;
        let raw = op::read(number, line.bytes)?;
        let fault = |reason| Stop::in_op(number, &raw.name, OpFault::at(reason, "/op", ""));
        let invalid = |fault| Stop::in_op(number, &raw.name, fault);
        match raw.name.as_str() {
            "create" => {
                if input.is_some() {
                    return Err(fault(OpReason::InputGiven));
                }
                let (defaults, rules) = op::create(&raw).map_err(invalid)?;
                let options = self.prepare(rules, number)?;
                let package = blank::package(&defaults)?;
                let check = Check {
                    options,
                    baseline: Baseline::empty(),
                };
                Ok(Started::Created(package, defaults.sheet_format(), check))
            }
            "open" => {
                let Some(opener) = input else {
                    return Err(fault(OpReason::InputMissing));
                };
                let rules = op::open(&raw).map_err(invalid)?;
                let options = self.prepare(rules, number)?;
                let (baseline, reader) = opener(&options)?;
                let limits = &options.limits.verify.package;
                let package = Package::open(reader, limits, &mut self.diagnostics)
                    .map_err(|error| Stop::Failed(Failure::of_package(error)))?;
                self.opened = true;
                let package = package.ok_or(Stop::Closed)?;
                Ok(Started::Opened(package, Check { options, baseline }))
            }
            _ => {
                let hint = camel_case(&raw.name)
                    .filter(|camel| matches!(camel.as_str(), "create" | "open"));
                let hint = hint.as_deref().unwrap_or("");
                Err(invalid(OpFault::at(OpReason::MissingOpen, "/op", hint)))
            }
        }
    }

    /// Reads the ops after the first, up to the `save` that ends the
    /// session, and writes the workbook.
    fn close<R: Read + Seek>(
        mut self,
        mut book: Book<'_, R>,
        dest: Dest<'_>,
        check: Check,
    ) -> Done {
        match self.body(&mut book) {
            Ok((line, properties)) => self.write(book, line, properties, dest, check),
            Err(stop) => self.stopped(stop),
        }
    }

    /// Applies each op up to `save`, checks that nothing but white space
    /// follows `save`, and returns the line number of `save` and the dates it
    /// gives.
    fn body<R: Read + Seek>(&mut self, book: &mut Book<'_, R>) -> Result<(u64, Properties), Stop> {
        loop {
            let Some(line) = self.next()? else {
                return Err(self.at_end(OpReason::MissingSave));
            };
            let number = line.number;
            let mut raw = op::read(number, line.bytes)?;
            if raw.name != "save" {
                let mut env = apply::Env {
                    book,
                    styles: &mut self.styles,
                    limits: &self.limits.edit,
                    diagnostics: &mut self.diagnostics,
                    salt: &mut *self.salt,
                };
                apply::op(&mut raw, number, &mut env)?;
                continue;
            }
            let invalid = |fault| Stop::in_op(number, &raw.name, fault);
            let properties = op::save(&raw, self.opened).map_err(invalid)?;
            if book.is_placeholder() {
                return Err(invalid(OpFault::bare(OpReason::NoSheetAdded, "addSheet")));
            }
            if let Some(after) = self.next()? {
                let fault = OpFault::bare(OpReason::LineAfterSave, "");
                return Err(Stop::in_op(after.number, &op::name(&after.bytes), fault));
            }
            return Ok((number, properties));
        }
    }

    /// The next line that holds something.
    fn next(&mut self) -> Result<Option<Line>, Stop> {
        Ok(self.lines.next()?)
    }

    /// The fault `reason` at the end of the ops, on the line after the last.
    fn at_end(&self, reason: OpReason) -> Stop {
        Stop::at(self.lines.last() + 1, OpFault::bare(reason, ""))
    }

    /// The options the policy and the `rules` of the op on line `line` make;
    /// the session reports the ops after line `line` under them.
    fn prepare(&mut self, rules: Option<Value>, line: u64) -> Result<Options, Stop> {
        let input = rules.as_ref().map_or(Input::Absent, Input::Value);
        match prepare(self.policy, input) {
            Prepared::Ready(options) => {
                self.fail_on = options.fail_on;
                self.other_apps = options.targets.names_other_apps();
                self.diagnostics = Diagnostics::with_limit(options.limits.max_diagnostics);
                Ok(*options)
            }
            Prepared::Invalid {
                diagnostics,
                fail_on,
            } => {
                let records = diagnostics
                    .into_iter()
                    .map(|record| located(record, line))
                    .collect();
                Err(Stop::Rules { records, fail_on })
            }
        }
    }
}

/// `record`, with the line of the op and the place of the rules in it added to
/// its location.
fn located(mut record: Record, line: u64) -> Record {
    let location: Location = std::mem::take(&mut record.location);
    record.location = location.with_line(line).with_pointer("/rules");
    record
}

#[cfg(test)]
mod tests;
