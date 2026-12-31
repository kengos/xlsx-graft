//! `ops`: workbooks written by write sessions of `xlsx-graft-host`, for Excel
//! to open (`make excel:check`). Each session is NDJSON in a file of
//! `src/ops/`, embedded in the binary and run by `write_path`.
//!
//! - `ops-create.xlsx` (`ops-create.ndjson`): `create`, `addSheet` (`Sheet1`) and
//!   `save` with the dates created 2026-01-01T00:00:00Z and modified 2026-11-30T12:00:00Z:
//!   a workbook of one empty sheet `Sheet1`, which replaces the built-in
//!   sheet (its part is `xl/worksheets/sheet2.xml`), with a
//!   `docProps/core.xml`.
//! - `ops-create-font.xlsx` (`ops-create-font.ndjson`): the same with the font
//!   Yu Gothic 11 and the row height 20 as the defaults.
//! - `ops-sheets.xlsx` (`ops-sheets.ndjson`): `create` and the sheet ops
//!   (`addSheet` three times, one at position 1, `renameSheet`, `moveSheet`,
//!   `setSheetState` to hidden, `activateSheet`, `setDefinedName` for the
//!   workbook and for a sheet, `removeDefinedName`), a `style` declaration
//!   that changes nothing in the workbook, and `save` with the dates: the
//!   sheets `Hidden` (hidden), `Summary` and `Values`, and the defined name
//!   `Total`.
//! - `ops-rows.xlsx` (`ops-rows.ndjson`): `create`, `addSheet` of `Rows` and
//!   `Empty`, three `style` declarations (a bold yellow header, a number
//!   format and a date format) and, in `Rows`, a `rows` op with a typed column
//!   of each kind and a cell format on three of them (a row that leaves out its
//!   `row`, a row 30 points high, a row of an error value and of a cell format
//!   of its own, a row 10 that holds a string of 32,768 characters, which is
//!   cut by one, and a string that needs `_xHHHH_` escapes), three `cell` ops
//!   (two in a row after the rows and one after that), a `merge`, two
//!   `columnWidth` ops, a `freezePanes` and a `protectSheet` with a password
//!   whose salt is fixed, and `save` with the dates: a workbook whose sheet
//!   `Empty` has no row. `{{LONG}}` in a session stands for the string of
//!   32,768 characters.
//! - `ops-formulas.xlsx` (`ops-formulas.ndjson`): `create`, `addSheet` of
//!   `Formulas`, a `rows` op of formulas with their results (a sum, an
//!   average, a string and a boolean), a `cell` op of an array formula over
//!   `F4:F6` and a `cell` op of a formula that spills (`SEQUENCE`), which
//!   gives the workbook a metadata part, and `save` with the dates: the
//!   workbook asks Excel to calculate it when it is opened.
//! - `ops-auto-filter.xlsx` (`ops-auto-filter.ndjson`): `create`, `addSheet` of
//!   `Sales 2026` and `Plain`, a `rows` op in each, an `autoFilter` on the rows
//!   of each, a `freezePanes` of the header row of the first, a `renameSheet`
//!   of `Plain` to `Renamed` after its filter, and `save` with the dates: each
//!   sheet has filter buttons, and the workbook the hidden defined name of the
//!   range of each.
//! - `ops-add-table.xlsx` (`ops-add-table.ndjson`): `create`, `addSheet` of
//!   `Report` and `Side by side`, in `Report` an `addTable` with no `lastRow`
//!   and a `rows` op of its rows after it, in `Side by side` two `addTable`
//!   ops in one row (one of the style `TableStyleDark11` with no filter
//!   buttons and an escape in the name of a column, one with no style and a
//!   `lastRow` that leaves out the last row), a `rows` op of the rows of both
//!   and an `autoFilter` beside them, a `cell` op of a formula that names the
//!   first table (`SUM(Sales[Amount])`), a `renameSheet` of `Report`, and
//!   `save` with the dates: three tables.
//! - `<stem>-table.<ext>` (`ops-table-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in the
//!   session stands for its name) an `addTable` in `AA1000:AB1001` whose
//!   columns are `Item` and `Amount`, a `cell` op in each cell below its header,
//!   and `save` with the modified date: the worksheet, which may have tables,
//!   gets one more.
//! - `<stem>-opened.<ext>` (`ops-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open` and `save` with the modified date
//!   2026-11-30T12:00:00Z, so the workbook is copied with only its modified
//!   date written anew (or its core properties added, when it has none).
//! - `<stem>-sheets.<ext>` (`ops-sheets-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, `addSheet` of `Added` at position 1,
//!   `setDefinedName` of `AddedCell`, `activateSheet` of `Added` and `save`
//!   with the modified date.
//! - `<stem>-rows.<ext>` (`ops-rows-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, `addSheet` of `Added` at position 1, two `style`
//!   declarations and a `rows` op in `Added` with a cell format on each of two
//!   columns and a row 24 points high, and `save` with the modified date: the
//!   styles part of the workbook is written again with the cell formats the
//!   rows use.
//! - `<stem>-formulas.<ext>` (`ops-formulas-opened.ndjson`) for each workbook
//!   of the fixtures folder: `open` with Excel 2024 in `targets` and LibreOffice
//!   24.8 in `bestEffort`, `addSheet` of `Formulas` at position 1, a `rows` op
//!   of two rows of numbers with formulas (with their results, which the
//!   targets drop), a `cell` op of a formula that spills, a `cell` op of an
//!   array formula, and `save` with the modified date: the workbook asks to be
//!   calculated when it is opened, the cached values of the formulas of its
//!   worksheets are removed, its `Application` in `docProps/app.xml` is
//!   `xlsx-graft` (so that an application that uses the cached values of a
//!   workbook Excel wrote calculates the formulas instead), and a workbook
//!   that had no metadata part is given one.
//!
//! - `<stem>-layout.<ext>` (`ops-layout-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in
//!   the session stands for its name) a `merge` of `AA1000:AB1001` and of
//!   `AD1000:AE1001` that an `unmerge` removes, a `columnWidth` of `B:D`
//!   and a `columnWidth` of `C` that is `null`, a `rowHeight` of rows 1 and 500
//!   and a `rowHeight` of row 2 that is `null`, a `freezePanes`, a
//!   `protectSheet` with a password whose salt is fixed, and `save` with the
//!   modified date. No workbook of the folder has a cell, a merged range or a
//!   table at those ranges.
//! - `<stem>-cells.<ext>` (`ops-cells-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, two `style` declarations (`Bold` and a yellow
//!   `Shaded`), and on its first worksheet (`{{SHEET}}` in the session stands
//!   for its name) a `cell` op of a `style` alone on each cell of `A1:C3` (one
//!   op for each, with no value: a cell there may be in a formula or a table
//!   header), and in `AA2000` to `AF2000` a `cell` op of a value (`AA2000`), of
//!   a value with a style (`AB2000`), of two styles one after the other
//!   (`AC2000`), of a string with a style that replaces the format (`AD2000`),
//!   of `null` (`AE2000`) and of a formula (`AF2000`), and `save` with the
//!   modified date: the cells are written with the cell formats laid over those
//!   the workbook has, and the workbook asks to be calculated when it is
//!   opened. No workbook of the folder has a cell in `AA2000` to `AF2000`.
//! - `<stem>-append.<ext>` (`ops-append-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in
//!   the session stands for its name) a `cell` op in `AA1000` and one in
//!   `AB1001`, a `merge` of `AA1000:AB1001` that clears the values it hides
//!   (the value of `AB1001`), two `appendRows` ops whose rows leave out `row`
//!   (the second with a row 24 points high), and `save` with the modified
//!   date: the rows are written after the last row the sheet has (row 1001 or
//!   a later one), and the workbook asks to be calculated when it is opened.
//! - `chart-replace.xlsx` (`ops-replace-opened.ndjson`): `chart.xlsx` with
//!   `open`, a `replaceRows` op of four rows on its first worksheet (rows 1
//!   to 4: one 24 points high, one with a `null` cell) and `save` with
//!   the modified date: the rows of the sheet are replaced, and the chart
//!   that reads them is kept.
//! - `pivot-ops.xlsx` (`ops-pivot-opened.ndjson`): `pivot.xlsx` with `open`, a
//!   `style` declaration (`Shaded`, yellow), the numbers 200, 300, 500 and 100
//!   in `B2` to `B5` of its sheet `Data` (the body of its table, which the
//!   cache of the pivot table reads), a `cell` op of a `style` alone on `B1` (a
//!   header cell of the table; the op writes no value to it) and `save` with
//!   the modified date: the pivot cache definition is set to refresh when the
//!   workbook is opened, so the pivot table adds up the new numbers.
//!
//! A session that does not end `ok` is `FixturesGenError::Ops`, whose message
//! holds the session's report as JSON.

#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use crate::repack::{io_error, workbooks};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_host::{Policy, WriteLimits, WriteRequest, write_path};
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_read::{ReadLimits, SheetKind, Workbook, WorkbookPart};

/// The workbooks made by `create`, and the session each is written by.
const CREATED: [(&str, &str); 7] = [
    ("ops-create.xlsx", include_str!("ops/ops-create.ndjson")),
    (
        "ops-create-font.xlsx",
        include_str!("ops/ops-create-font.ndjson"),
    ),
    ("ops-sheets.xlsx", include_str!("ops/ops-sheets.ndjson")),
    ("ops-rows.xlsx", include_str!("ops/ops-rows.ndjson")),
    ("ops-formulas.xlsx", include_str!("ops/ops-formulas.ndjson")),
    (
        "ops-auto-filter.xlsx",
        include_str!("ops/ops-auto-filter.ndjson"),
    ),
    (
        "ops-add-table.xlsx",
        include_str!("ops/ops-add-table.ndjson"),
    ),
];

/// The sessions that open a workbook, and the suffix of the name each writes
/// it under: one that saves it with a new modified date, one that adds a
/// sheet and a defined name first, one that adds a sheet with rows, one
/// that changes the layout of its first worksheet, one that adds a sheet
/// of formulas for targets that include an application other than Excel, one
/// that writes cells and cell formats on its first worksheet, one
/// that clears merged values and appends rows on its first worksheet, and one
/// that adds a table to its first worksheet.
const OPENED: [(&str, &str); 8] = [
    ("opened", include_str!("ops/ops-opened.ndjson")),
    ("sheets", include_str!("ops/ops-sheets-opened.ndjson")),
    ("rows", include_str!("ops/ops-rows-opened.ndjson")),
    ("layout", include_str!("ops/ops-layout-opened.ndjson")),
    ("formulas", include_str!("ops/ops-formulas-opened.ndjson")),
    ("cells", include_str!("ops/ops-cells-opened.ndjson")),
    ("append", include_str!("ops/ops-append-opened.ndjson")),
    ("table", include_str!("ops/ops-table-opened.ndjson")),
];

/// The workbooks of the fixtures folder that one session opens, each with the
/// workbook written from it and the session that writes it: the chart
/// workbook, whose first worksheet's rows `replaceRows` replaces, and the
/// pivot workbook, whose table body is written and whose pivot cache is set to
/// refresh.
const SINGLE: [(&str, &str, &str); 2] = [
    (
        "chart.xlsx",
        "chart-replace.xlsx",
        include_str!("ops/ops-replace-opened.ndjson"),
    ),
    (
        "pivot.xlsx",
        "pivot-ops.xlsx",
        include_str!("ops/ops-pivot-opened.ndjson"),
    ),
];

/// What stands for the name of the first worksheet of the workbook in a
/// session, written to sit inside a JSON string.
const SHEET: &str = "{{SHEET}}";

/// What stands for a string of 32,768 characters in a session, the most
/// UTF-16 code units plus one that a cell holds, so a cell of it is cut.
const LONG: &str = "{{LONG}}";

/// Runs `ops` for `args`, the two directories that follow it: the one the
/// workbooks to open are read from and the one the workbooks are written to,
/// which is created if it does not exist. Each workbook written is a line of
/// `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [from, to] = args else {
        return Err(FixturesGenError::Usage);
    };
    let to = Path::new(to);
    fs::create_dir_all(to).map_err(io_error(to))?;
    for (name, ops) in CREATED {
        let target = to.join(name);
        session(ops, None, &target)?;
        writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
    }
    for source in workbooks(Path::new(from))? {
        let stem = source.file_stem().unwrap_or_default().to_string_lossy();
        let ext = source.extension().unwrap_or_default().to_string_lossy();
        for (suffix, ops) in OPENED {
            let target = to.join(format!("{stem}-{suffix}.{ext}"));
            opened(ops, &source, &target)?;
            writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
        }
    }
    for (from_name, to_name, ops) in SINGLE {
        let target = to.join(to_name);
        opened(ops, &Path::new(from).join(from_name), &target)?;
        writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
    }
    Ok(())
}

/// Runs the session `ops` over the workbook at `source`, with the name of its
/// first worksheet where the session has `{{SHEET}}`, and writes the workbook
/// to `target`.
fn opened(ops: &str, source: &Path, target: &Path) -> Result<(), FixturesGenError> {
    let sheet = first_worksheet(source)
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    session(&ops.replace(SHEET, &sheet), Some(source), target)
}

/// The name of the first worksheet of the workbook at `source`, empty when
/// the workbook cannot be read or has none: the session that names it is then
/// refused, and its report says why.
fn first_worksheet(source: &Path) -> String {
    let find = || {
        let file = File::open(source).ok()?;
        let mut diagnostics = Diagnostics::new();
        let mut package = Package::open(file, &Limits::default(), &mut diagnostics).ok()??;
        let workbook = Workbook::find(&package, &mut diagnostics)?;
        let limits = ReadLimits::default();
        let read = WorkbookPart::read(&mut package, &workbook, &limits, &mut diagnostics);
        let book = read.ok()??;
        let sheets = book.sheets().iter();
        let mut worksheets = sheets.filter(|sheet| {
            sheet
                .part()
                .is_some_and(|part| part.kind() == SheetKind::Worksheet)
        });
        worksheets.next().map(|sheet| sheet.name().to_owned())
    };
    find().unwrap_or_default()
}

/// Runs the session `ops` over the workbook at `input` (none for a session
/// that creates one) and writes the workbook to `target`.
fn session(ops: &str, input: Option<&Path>, target: &Path) -> Result<(), FixturesGenError> {
    let ops = ops.replace(LONG, &"x".repeat(32_768));
    let mut reader = ops.as_bytes();
    // A fixed salt, so that a session writes the same workbook each time.
    let mut salt = || Ok([0; 16]);
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let report = write_path(request, input, target);
    if report.ok {
        return Ok(());
    }
    Err(FixturesGenError::Ops {
        path: target.to_owned(),
        detail: report.to_json().unwrap_or_default(),
    })
}
