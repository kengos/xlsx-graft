//! xlsx-graft host: what the hosts (the CLI, the C ABI and the MCP server)
//! share to verify a workbook and to view one (its tree, its list of sheets,
//! its defined names and the cells of a sheet), so that each reads the policy,
//! the rules and the options of a view, and writes the result, the same way.
//!
//! A verification has three parts:
//!
//! 1. The **policy** ([`Policy`]) is the host's: the limits a workbook is
//!    held to ([`LIMITS`] lists each with its hard max), what it
//!    forbids, whether it denies the scheduled functions (`denyScheduled`)
//!    before the version that will deny them, and how strict the result is.
//! 2. The **rules** are the caller's, with the template's keys: `targets`,
//!    `bestEffort`, `functions.allow`, `parts.allow` and `failOn`.
//! 3. [`prepare`], [`prepare_parts`] or [`prepare_request`] reads both,
//!    and [`verify_path`], [`verify_bytes`] or [`verify`] runs the check
//!    and gives the [`Report`], which [`Report::to_json`] writes as the
//!    JSON each host returns; [`ReportText`] writes it as the text a person
//!    reads.
//!
//! A fault of the policy or the rules is reported as a diagnostic
//! (`policy_invalid`, `rules_invalid`, `target_invalid`), all of them at
//! once, and the workbook is not opened; the report then holds only the
//! `policy_invalid`, `rules_invalid` and `target_invalid` records (and the
//! `diagnostics_truncated` notice, when there are more than it lists).
//! The engine failing to open or read the package is the report's `error`
//! (`io`), not a Rust error, so that every host returns the same object.
//!
//! The policy and the rules are JSON a host passes in: they are read as
//! untrusted input, under a size bound ([`MAX_SETTING_BYTES`],
//! [`MAX_REQUEST_BYTES`]), and an unknown key is a fault.
//!
//! # Views
//!
//! A view shows what a workbook holds rather than checking it. [`tree`],
//! [`tree_path`] and [`tree_bytes`] give the [`View`] of a [`Tree`]: the
//! parts of the package and the relationships between them, which
//! [`View::to_json`] writes as the JSON each host returns and [`TreeText`]
//! writes as the tree a person reads. [`describe_sheet`],
//! [`describe_sheet_path`] and [`describe_sheet_bytes`] give the [`View`] of
//! a [`Grid`]: the cells of one sheet, which a [`SheetRequest`] says (the
//! sheet, a range, and how many rows and columns), and which [`GridText`]
//! writes as a table. [`sheets`] and [`sheets_path`] give the [`View`] of a
//! [`SheetList`]: the sheets of the workbook, which [`SheetListText`] writes
//! as a table. [`defined_names`](fn@defined_names) and
//! [`defined_names_path`] give the [`View`] of [`DefinedNames`]: the defined
//! names of the workbook that a [`DefinedNamesRequest`] asks for, which
//! [`DefinedNamesText`] writes as a table. A view takes the [`HostLimits`] of a
//! policy and no rules, and has the `ok`, `error` and `diagnostics` of a
//! [`Report`], with the keys of what it shows after them. A view has no
//! `failOn` and no `counts`; see [`View`] for what decides its `ok`.
//!
//! # Saving
//!
//! A host that writes a workbook verifies what it wrote before it keeps it.
//! [`baseline_path`] and [`baseline_bytes`] verify the input of the write and
//! return its [`Baseline`]; [`save_verified_path`] and
//! [`save_verified_bytes`] run the write (a closure that gives
//! `PackageEdit::finish` its writer), verify what it wrote under the same
//! [`Options`], and keep it only when the check passes: the file at the path
//! is replaced, or the bytes are returned in [`Saved::bytes`]. Otherwise the
//! file is as it was and no temporary file is left.
//!
//! The findings of what was written are split by the baseline. The ones the
//! input already had are [`Saved::carried`]: reported, never failing the save
//! (a macro the rules deny, in a workbook that holds one). The ones the write
//! introduced are [`Saved::introduced`], and decide [`Saved::ok`] by
//! `failOn`, as they do for a [`Report`]; a finding dropped past
//! `maxDiagnostics` also decides [`Saved::ok`] by `failOn`, since it cannot
//! be compared. A failure to read the input is the [`Report`] that
//! `baseline_path` or `baseline_bytes` returns; a failure to write the output,
//! or to read it back, is a [`SelfVerifyError`].
//!
//! # Rows
//!
//! [`rows::read_rows`] reads one batch of rows from JSON (`columns`, the
//! column types and cell formats, and `rows`, each with its number and cells)
//! into the `Row` values a `RowsWriter` takes, one row at a time: each row is
//! checked and given to the caller's `push` as soon as it is read, and no JSON
//! value tree of the batch is built. The JSON's shape is in
//! `engine/reference/pages/rows-json.md`, and the order of its faults is in
//! the `# Errors` of [`rows::read_rows`].
//!
//! # Writing
//!
//! A write session makes or opens a workbook, applies the ops a caller sends
//! as NDJSON, and writes the result. [`write_path`] runs one over a file and
//! writes a file; [`write_bytes`] runs one in memory. A [`WriteRequest`] gives
//! the ops, the [`Policy`] and the [`WriteLimits`], and the [`WriteReport`]
//! has the keys of a [`Report`] and the `carriedDiagnostics` of what the input
//! workbook already had. A host makes the request with [`WriteSetup`], which
//! reads the policy (a fault of it is the session's result, [`WriteReport`]
//! `policy_invalid`) and gives the limits and the salt source. An op that is
//! not valid is `op_invalid`, with the `line` and the `pointer` of the fault
//! in the diagnostic's location, and the first fault ends the session with no
//! workbook written. The ops, `create`, `open` and `save` for now, are in the
//! module's documentation.
//!
//! # Functions
//!
//! [`describe_function`] looks up a function by the name a formula writes
//! (with or without `_xlfn.` and `_xlws.`, in any case) and gives the
//! [`FunctionDescription`] of what the compatibility table says of it: its
//! versions in each application, the features it needs, its safety and the
//! sources. [`FunctionDescription::to_json`] writes the JSON each host
//! returns and [`FunctionText`] the text a person reads. A name the table does
//! not list is described as unknown, not as an error.

mod defined_names;
mod formula;
mod function;
mod input;
mod open;
mod policy;
mod prepare;
mod quoted;
mod report;
pub mod rows;
mod rules;
mod save;
mod sheet;
mod sheets;
mod skip;
#[cfg(test)]
mod support;
mod text;
mod tree;
mod value;
mod view;
mod walk;
mod write;

pub use defined_names::{
    DefinedNames, DefinedNamesRequest, DefinedNamesText, ListedName, NameText, defined_names,
    defined_names_path,
};
pub use formula::{FormulaOmitted, StatedFormula};
pub use function::{FunctionDescription, FunctionText, describe_function};
pub use input::{Input, MAX_REQUEST_BYTES, MAX_SETTING_BYTES, read_setting};
pub use policy::Policy;
pub use policy::limits::{HostLimits, LIMITS, LimitKey, ReadOnlyLimits, WriteOnlyLimits};
pub use prepare::{
    Options, Prepared, RequestError, check_policy, prepare, prepare_parts, prepare_request,
};
pub use report::{Counts, FailOn, Failure, Report};
pub use save::{
    Saved, SelfVerifyError, baseline_bytes, baseline_path, save_verified_bytes, save_verified_path,
};
pub use sheet::{
    Grid, GridCell, GridRow, GridSheet, GridText, SheetArgumentsError, SheetRequest,
    SheetRequestError, Truncated, describe_sheet, describe_sheet_bytes, describe_sheet_path,
};
pub use sheets::{ListedSheet, SheetList, SheetListText, sheets, sheets_path};
pub use text::{DiagnosticsText, ReportText};
pub use tree::{
    Tree, TreePart, TreeRelationship, TreeTarget, TreeText, tree, tree_bytes, tree_path,
};
pub use value::{Escape, serialize_value, write_escaped, write_value};
pub use view::{View, ViewOptionsError, sheet_options, tree_options};
pub use write::{
    RowsOp, SheetEntry, StylesPartReport, WriteLimits, WriteReport, WriteRequest, WriteSetup,
    write_bytes, write_path,
};
/// A diagnostic with where it was found: what [`Policy::read`] returns for
/// each fault, and what [`Report::diagnostics`] lists.
pub use xlsx_graft_diagnostics::Record;
/// Which sheet a [`SheetRequest`] asks for: by name or by index.
pub use xlsx_graft_read::SheetChoice;
/// The findings of the input of a save, kept to tell which of the findings of
/// what it writes the write introduced ([`baseline_path`], [`baseline_bytes`]).
pub use xlsx_graft_verify::Baseline;

use crate::open::open_regular;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_verify::{DefaultFunctions, VerifyError};

/// Verifies the workbook `reader` holds under `prepared`.
///
/// Nothing is read when `prepared` is invalid; the report holds its faults.
/// A failure to read the package is the report's `error`.
pub fn verify<R: Read + Seek>(reader: R, prepared: &Prepared) -> Report {
    let options = match prepared {
        Prepared::Ready(options) => options,
        Prepared::Invalid {
            diagnostics,
            fail_on,
        } => return Report::refused(diagnostics.clone(), *fail_on),
    };
    let mut diagnostics = Diagnostics::with_limit(options.limits.max_diagnostics);
    let run = xlsx_graft_verify::verify(
        reader,
        &options.limits.verify,
        &options.rules,
        &DefaultFunctions,
        &options.targets,
        &mut diagnostics,
    );
    let error = run.err().map(|VerifyError::Package(error)| {
        Failure::io(format!("the package could not be read: {error}"))
    });
    Report::finished(diagnostics, options.fail_on, error)
}

/// Verifies the workbook at `path` under `prepared`; a file that cannot be
/// opened, and a path that is not a regular file (a directory, a named pipe,
/// a device; a link is followed), which is not opened at all so that opening
/// it cannot block, is the report's `error`.
pub fn verify_path(path: &Path, prepared: &Prepared) -> Report {
    let options = match prepared {
        Prepared::Ready(options) => options,
        Prepared::Invalid { .. } => return verify(Cursor::new(&[][..]), prepared),
    };
    match open_regular(path) {
        Ok(reader) => verify(reader, prepared),
        Err(failure) => Report::finished(Diagnostics::new(), options.fail_on, Some(failure)),
    }
}

/// Verifies the workbook `bytes` holds under `prepared`, without copying it.
pub fn verify_bytes(bytes: &[u8], prepared: &Prepared) -> Report {
    verify(Cursor::new(bytes), prepared)
}

#[cfg(test)]
mod tests;
