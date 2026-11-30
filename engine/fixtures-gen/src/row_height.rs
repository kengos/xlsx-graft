//! `row-height`: eleven workbooks that have the same two rows of the first
//! sheet `Sheet1` under a different combination of the Normal cell
//! style's font, `sheetFormatPr` and `x14ac:dyDescent`, for Excel for Mac to
//! open (`make excel:check ... ROWS=...`) and show which row height each
//! gives.
//! Row 1 has no `ht` and no `customHeight`; row 2 has the height H and
//! `customHeight="1"`. MS-XLSX 2.5.3 says that `x14ac:dyDescent` sets
//! `customHeight` to true even when `customHeight` is false, so in the
//! workbooks 5 and 6, which write `dyDescent` on row 1, row 1 is by MS-XLSX
//! not a row of automatic height. A difference of row 1 between the workbooks
//! 3 and 5 therefore cannot tell the value of `dyDescent` from that rule.
//!
//! Each workbook is the built-in blank workbook of `xlsx-graft-write`'s
//! `blank` module for the font, with its worksheet part replaced by
//! [`parts::worksheet`], and (for the workbooks 6, 7 and 10) its styles part
//! replaced by [`parts::styles`], and (for the workbook 10) a theme part
//! added. The worksheet part is built here because a `NewWorksheet` or a
//! `RowsWriter` writes neither the `ht` of a row nor `x14ac:dyDescent`, and
//! fixtures-gen does not change the engine's writers to write them. Only the
//! workbook 11 has a `sheetViews` in its worksheet, which the writers always
//! write (the reason is in the doc of `FrozenPanes::write_sheet_views`); the
//! workbooks 1 to 10 have none, to be compared with it.
//!
//! | workbook | font | `sheetFormatPr` | H | other |
//! | --- | --- | --- | --- | --- |
//! | `01-auto` | Yu Gothic 11 | none | 20 | |
//! | `02-default-15` | Yu Gothic 11 | `defaultRowHeight="15"` | 15 | |
//! | `03-custom-20` | Yu Gothic 11 | `defaultRowHeight="20" customHeight="1"` | 20 | |
//! | `04-custom-30` | Yu Gothic 11 | `defaultRowHeight="30" customHeight="1"` | 30 | |
//! | `05-dy-descent` | Yu Gothic 11 | as 03 and `x14ac:dyDescent="0.4"` | 20 | `dyDescent` on both rows; by MS-XLSX 2.5.3 row 1 is then a row of custom height |
//! | `06-known-fonts` | Yu Gothic 11 | as 05 | 20 | `x14ac:knownFonts="1"` on `fonts` (MS-XLSX 2.2.4.9 says on `font`; Windows Excel is remembered to write `fonts`, not checked against a primary source); row 1 as in 05 |
//! | `07-calibri-cell-font` | Calibri 11 | as 03 | 20 | A1 has a cell format of Yu Gothic 11 |
//! | `08-ms-gothic` | MS Gothic 11 | as 03 | 20 | |
//! | `09-arial-10` | Arial 10 | as 03 | 20 | |
//! | `10-theme` | Yu Gothic 11, `scheme="minor"` | as 03 | 20 | a theme whose fonts are Yu Gothic |
//! | `11-sheet-views` | Yu Gothic 11 | as 03 | 20 | `<sheetViews><sheetView workbookViewId="0"/></sheetViews>` after the `dimension`; the workbooks 1 to 10 have none |

mod books;
mod parts;
mod theme;

use crate::FixturesGenError;
use crate::blank::write_edit;
use books::{BOOKS, Book};
use parts::Text;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use theme::THEME;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, PartName};
use xlsx_graft_write::blank::{self, DefaultFont, Defaults};
use xlsx_graft_write::{Link, LinkSource, PackageEdit, WriteLimits};

/// The relationship type of a workbook's theme (ECMA-376-1:2016 §14.2.7
/// Theme Part, ECMA-376-2:2021 §6.5 relationships).
const THEME_RELATIONSHIP: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

/// The content type of a theme part.
const THEME_CONTENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.theme+xml";

/// Runs `row-height` for `args`, the one directory that follows it, created
/// if it does not exist. Each workbook written is a line of `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [dir] = args else {
        return Err(FixturesGenError::Usage);
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir).map_err(|source| FixturesGenError::Io {
        path: dir.to_owned(),
        source,
    })?;
    for book in &BOOKS {
        let path = dir.join(book.name);
        write_book(&path, book).map_err(|error| FixturesGenError::RowHeight {
            path: path.clone(),
            detail: error.to_string(),
        })?;
        writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)?;
    }
    Ok(())
}

/// The part name `name`, or an error whose message starts with `name`.
fn part(name: &str) -> Result<PartName, Box<dyn Error>> {
    PartName::parse(name).map_err(|reason| format!("{name}: {reason:?}").into())
}

/// Writes `book` to `path`, replacing the file there only once the whole
/// workbook is written.
fn write_book(path: &Path, book: &Book) -> Result<(), Box<dyn Error>> {
    let font = DefaultFont::new(book.font.0, book.font.1)?;
    let styles = parts::styles(book, &font);
    let package = blank::package(&Defaults::new(Some(font), None)?)?;
    let mut edit = PackageEdit::new(package);
    let sheet = Text(parts::worksheet(book));
    edit.replace(&part("/xl/worksheets/sheet1.xml")?, Box::new(sheet))?;
    if let Some(text) = styles {
        edit.replace(&part("/xl/styles.xml")?, Box::new(Text(text)))?;
    }
    if book.theme {
        let link = Link {
            source: LinkSource::Part(part("/xl/workbook.xml")?),
            rel_type: THEME_RELATIONSHIP.to_owned(),
        };
        let content_type = ContentType::parse(THEME_CONTENT_TYPE).ok_or(THEME_CONTENT_TYPE)?;
        let name = part("/xl/theme/theme1.xml")?;
        edit.add(
            name,
            content_type,
            Box::new(Text(THEME.to_owned())),
            Some(link),
        )?;
    }
    write_edit(path, edit, &WriteLimits::default(), &mut Diagnostics::new())
}

#[cfg(test)]
mod tests;
