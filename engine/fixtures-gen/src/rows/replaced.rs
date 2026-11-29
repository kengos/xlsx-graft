//! `rows-replaced.xlsx`: the workbook `chart.xlsx` of the fixtures folder with
//! the rows of its first sheet `Sheet1` replaced by the 5,000 rows of
//! [`super::data`] (`SheetEdit::replace_rows`), for Excel to open
//! (`make excel:check`).
//!
//! `chart.xlsx` has a column chart over `A1:B4` of `Sheet1` (a `drawing` after
//! `sheetData`), and no formula, `calcChain` or table, so replacing the rows
//! needs no recalculation and no header to keep. The values the chart part
//! caches (`c:numCache`, `c:strCache`) stay as they were; Excel reads the
//! cells again when it opens the workbook. The same `SheetEdit` also
//! sets the widths of columns A to D and freezes the first row, the calls
//! that are accepted together with the replacement. The rows end with a row
//! 5,002 that has a height and no cell. The `dimension` is `A1:N5000`. The cell
//! formats of the dates, times, date-times and elapsed times are added to the
//! styles part of `chart.xlsx` with `StylesEdit`. The strings are inline, so
//! the `sharedStrings` part of the workbook keeps the strings of the cells
//! that were replaced, unused.
//!
//! The first sheet and the styles part are taken to be the parts
//! `/xl/worksheets/sheet1.xml` and `/xl/styles.xml`, which they are in
//! `chart.xlsx`.

use super::data::{Formats, rows};
use crate::repack::codes;
use std::error::Error;
use std::fs::File;
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_read::ReadLimits;
use xlsx_graft_spool::TempFiles;
use xlsx_graft_style::{StyleLimits, StylesEdit};
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::{PackageEdit, WriteLimits, write_file_atomically};

/// The workbook this is made from, in the fixtures folder.
pub(super) const SOURCE: &str = "chart.xlsx";

/// The workbook written.
pub(super) const BOOK: &str = "rows-replaced.xlsx";

/// The part of the first sheet of [`SOURCE`].
const SHEET: &str = "/xl/worksheets/sheet1.xml";

/// The styles part of [`SOURCE`].
const STYLES: &str = "/xl/styles.xml";

/// The index in `package` and the name of the part called `name`.
fn find(package: &Package<File>, name: &str) -> Option<(usize, PartName)> {
    let mut parts = package.parts().iter().enumerate();
    let found = parts.find(|(_, part)| part.name().as_str() == name);
    found.map(|(index, part)| (index, part.name().clone()))
}

/// Writes [`BOOK`] to `path` from the workbook `source`, replacing the file
/// there only once the whole workbook is written.
pub(super) fn write(source: &Path, path: &Path) -> Result<(), Box<dyn Error>> {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let file = File::open(source)?;
    let opened = Package::open(file, &Limits::default(), &mut diagnostics)?;
    let mut package = opened.ok_or(codes(&diagnostics))?;
    let (_, sheet_name) = find(&package, SHEET).ok_or("the workbook has no first sheet part")?;
    let (styles, styles_name) = find(&package, STYLES).ok_or("the workbook has no styles part")?;
    let xml_limit = ReadLimits::default().xml.max_bytes;
    let read = package.read_xml_part(styles, xml_limit, &mut diagnostics)?;
    let bytes = read.ok_or(codes(&diagnostics))?;
    let mut styles = StylesEdit::read(&bytes, &StyleLimits::default())?;
    let formats = Formats::add(&mut styles)?;
    let opened = SheetEdit::open(&mut package, &sheet_name, &limits, &mut diagnostics)?;
    let mut edit = opened.ok_or(codes(&diagnostics))?;
    edit.replace_rows(rows(&mut TempFiles::new(), &formats, true)?)?;
    edit.set_column_width(1, 4, Some(18.0))?;
    edit.freeze_panes(1, 0)?;
    let mut package_edit = PackageEdit::new(package);
    edit.apply(&mut package_edit)?;
    package_edit.replace(&styles_name, Box::new(styles))?;
    let written = write_file_atomically(path, |file| {
        let finished = package_edit.finish(file, &mut TempFiles::new(), &limits, &mut diagnostics);
        finished.map(|done| done.map(|_| ()))
    })?;
    written.ok_or("the workbook is not written")?;
    Ok(())
}
