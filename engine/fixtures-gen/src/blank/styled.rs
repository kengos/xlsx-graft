//! The two workbooks of `blank` that exercise the styles part and the core
//! properties part of a created workbook: `blank-styled.xlsx`, whose styles
//! part is the one `StylesEdit::blank` makes and whose core properties part is
//! added, and `blank-modified.xlsx`, that workbook with its modified date
//! written anew.

use super::{create, write_edit};
use std::error::Error;
use std::fs::File;
use std::path::Path;
use xlsx_graft_cell::DateTime;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, Limits, Package, PartName};
use xlsx_graft_style::{
    Color, Fill, Font, PatternType, STYLES_CONTENT_TYPE, STYLES_RELATIONSHIP_TYPE, Style,
    StyleLimits, StylesEdit,
};
use xlsx_graft_write::blank::{self, Defaults};
use xlsx_graft_write::core_properties::{CoreDates, set_core_dates};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{Link, LinkSource, PackageEdit, WriteLimits};

/// The name of the styles part of the built-in workbook, which is removed.
const BUILT_IN_STYLES: &str = "/xl/styles.xml";

/// The name the new styles part is added under: a name that is not
/// [`BUILT_IN_STYLES`], since the name of a part removed cannot be added
/// again.
const NEW_STYLES: &str = "/xl/styles2.xml";

/// The workbook part.
const WORKBOOK: &str = "/xl/workbook.xml";

/// The cell format of the cells of rows 3 and 4: bold, filled solid yellow,
/// with the number format `0.00`.
fn style() -> Style {
    Style {
        font: Some(Font {
            bold: Some(true),
            ..Font::default()
        }),
        fill: Some(Fill::Pattern {
            pattern: PatternType::Solid,
            foreground: Some(Color::Rgb([0xFF, 0xFF, 0xD9, 0x66])),
            background: None,
        }),
        number_format: Some("0.00".to_owned()),
        ..Style::default()
    }
}

/// The dates of `created` and `modified`, ISO 8601 text in UTC.
fn dates(created: &str, modified: &str) -> Result<CoreDates, Box<dyn Error>> {
    let (created, modified) = (DateTime::from_iso(created)?, DateTime::from_iso(modified)?);
    Ok(CoreDates::new(created, modified)?)
}

/// The part name `name`, or, when `PartName::parse` does not accept `name`,
/// an error whose message starts with `name`.
pub(super) fn part(name: &str) -> Result<PartName, Box<dyn Error>> {
    PartName::parse(name).map_err(|reason| format!("{name}: {reason:?}").into())
}

/// Writes `blank-styled.xlsx` to `path`: the create procedure on the
/// built-in workbook with the default font, its styles part replaced by the
/// one of `StylesEdit::blank` with [`style`] added, and core properties of
/// the dates 2026-01-01T00:00:00Z and 2026-11-28T12:34:56Z.
///
/// The workbook is made with `Defaults::default()` (Calibri 11), so the font
/// of the styles part of `StylesEdit::blank` matches the font the worksheets'
/// `defaultRowHeight` is computed from.
pub(super) fn write_styled(path: &Path) -> Result<(), Box<dyn Error>> {
    let defaults = Defaults::default();
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut styles = StylesEdit::blank(&StyleLimits::default())?;
    let index = styles.edit_mut().cell_format(0, &style())?;
    let mut package = blank::package(&defaults)?;
    let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)?
        .ok_or("the built-in workbook is not read")?;
    create(&mut structure, &defaults, "Sheet1", Some(index))?;
    let mut edit = PackageEdit::new(package);
    // The structure edit rewrites the workbook part and its relationships
    // first, then the styles part is replaced.
    structure.apply(&mut edit)?;
    edit.remove(&part(BUILT_IN_STYLES)?)?;
    let content_type = ContentType::parse(STYLES_CONTENT_TYPE).ok_or(STYLES_CONTENT_TYPE)?;
    let link = Link {
        source: LinkSource::Part(part(WORKBOOK)?),
        rel_type: STYLES_RELATIONSHIP_TYPE.to_owned(),
    };
    let name = part(NEW_STYLES)?;
    edit.add(name, content_type, Box::new(styles), Some(link))?;
    let dates = dates("2026-01-01T00:00:00", "2026-11-28T12:34:56")?;
    set_core_dates(&mut edit, &dates, &limits)?;
    write_edit(path, edit, &limits, &mut diagnostics)
}

/// Writes `blank-modified.xlsx` to `path`: the workbook at `styled` opened
/// again, with `set_core_dates` of the dates 2026-12-01T00:00:00Z. It has the
/// core properties part, so only its `modified` is written anew.
pub(super) fn write_modified(styled: &Path, path: &Path) -> Result<(), Box<dyn Error>> {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let package = Package::open(File::open(styled)?, &Limits::default(), &mut diagnostics)?
        .ok_or("the styled workbook is not read")?;
    let mut edit = PackageEdit::new(package);
    let dates = dates("2026-12-01T00:00:00", "2026-12-01T00:00:00")?;
    set_core_dates(&mut edit, &dates, &limits)?;
    write_edit(path, edit, &limits, &mut diagnostics)
}
