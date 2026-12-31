//! `StylesPart`: the styles part opened from a workbook that has one, from one
//! that has none, and each way opening it is refused or ends the session.

use super::{Open, StylesPart, content_type, io_failure, item};
use crate::support::{assert_said_at_length, long_error, main_rels, package, rel_of, rels};
use crate::write::stop::{Refused, Stop};
use xlsx_graft_diagnostics::{Diagnostics, Limit, OpRefusal};
use xlsx_graft_package::{Limits, Package, PackageError};
use xlsx_graft_style::{Style, StyleError, StyleKind};
use xlsx_graft_write::WriteLimits;

const SHEET: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
const STYLES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
const BOOK: &str = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
const SHEET_XML: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
const STYLES_XML: &str = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellXfs count="1"><xf/></cellXfs></styleSheet>"#;

type Book = Package<std::io::Cursor<Vec<u8>>>;

/// A workbook with the styles relationships `styles` (each a target) and the
/// parts `parts`.
fn workbook(styles: &[&str], parts: &[(&str, &str)]) -> Book {
    let mut relationships = vec![rel_of("rId1", SHEET, "worksheets/sheet1.xml")];
    for (index, target) in styles.iter().enumerate() {
        relationships.push(rel_of(&format!("rId{}", index + 2), STYLES, target));
    }
    let relationships = rels(&relationships.concat());
    let mut entries = vec![
        ("_rels/.rels", main_rels()),
        ("xl/workbook.xml", BOOK.to_owned()),
        ("xl/_rels/workbook.xml.rels", relationships),
        ("xl/worksheets/sheet1.xml", SHEET_XML.to_owned()),
    ];
    entries.extend(parts.iter().map(|(name, xml)| (*name, (*xml).to_owned())));
    let entries: Vec<(&str, &str)> = entries.iter().map(|(n, x)| (*n, x.as_str())).collect();
    let bytes = package(&entries);
    Package::open(
        std::io::Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap()
}

/// Opens the styles part of `package`; the diagnostics pushed come back too.
fn opened(package: &mut Book, strict: bool) -> (Result<StylesPart, Stop>, Diagnostics) {
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut open = Open {
        package,
        strict,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 7,
        op: "rows",
    };
    (StylesPart::open(&mut open), diagnostics)
}

fn refused(stop: Stop) -> Box<Refused> {
    let Stop::Refused(refused) = stop else {
        panic!("not refused");
    };
    refused
}

#[test]
fn the_styles_part_the_workbook_has_is_read_and_takes_a_cell_format() {
    let mut book = workbook(&["styles.xml"], &[("xl/styles.xml", STYLES_XML)]);
    let (part, _) = opened(&mut book, false);
    let Ok(mut part @ StylesPart::Existing { .. }) = part else {
        panic!("not the part of the workbook");
    };
    assert_eq!(part.cell_formats_added(), 0);
    let bold = Style::default();
    assert_eq!(part.edit_mut().cell_format(0, &bold).ok(), Some(0));
    let italic = Style {
        font: Some(xlsx_graft_style::Font {
            italic: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(part.edit_mut().cell_format(0, &italic).ok(), Some(1));
    assert_eq!(part.cell_formats_added(), 1);
}

#[test]
fn a_workbook_without_a_styles_part_gets_the_built_in_one_unless_it_is_strict() {
    let mut book = workbook(&[], &[]);
    let (part, _) = opened(&mut book, false);
    let Ok(mut part @ StylesPart::Blank { .. }) = part else {
        panic!("not the built-in part");
    };
    assert_eq!(part.cell_formats_added(), 0);
    let money = Style::number_format("0.00");
    assert_eq!(part.edit_mut().cell_format(0, &money).ok(), Some(1));
    assert_eq!(part.cell_formats_added(), 1);
    let (strict, _) = opened(&mut book, true);
    let Err(stop) = strict else {
        panic!("not refused");
    };
    let refused = refused(stop);
    assert_eq!(refused.reason, OpRefusal::StylesMissingStrict);
    assert_eq!((refused.line, refused.op.as_str()), (7, "rows"));
    assert_eq!(refused.pointer, "");
}

#[test]
fn two_styles_relationships_to_different_parts_leave_the_part_unknown() {
    let parts = [("xl/styles.xml", STYLES_XML), ("xl/other.xml", STYLES_XML)];
    let mut book = workbook(&["styles.xml", "other.xml"], &parts);
    let (part, diagnostics) = opened(&mut book, false);
    let Err(stop) = part else {
        panic!("not refused");
    };
    let refused = refused(stop);
    assert_eq!(refused.reason, OpRefusal::RelationshipsUnknown);
    assert_eq!(refused.hint, "/xl/_rels/workbook.xml.rels");
    assert!(diagnostics.has_errors());
}

#[test]
fn a_styles_part_that_cannot_be_read_ends_the_session_with_the_diagnostic_at_the_part() {
    let mut book = workbook(&["styles.xml"], &[("xl/styles.xml", "<styleSheet")]);
    let (part, diagnostics) = opened(&mut book, false);
    assert!(matches!(part, Err(Stop::Closed)));
    let records = diagnostics.finish();
    assert_eq!(records.len(), 1);
    let part = records[0].location.part.as_ref();
    assert_eq!(part.map(|part| part.as_str()), Some("/xl/styles.xml"));
}

#[test]
fn a_styles_part_with_more_items_than_the_limit_is_refused_with_the_item_and_the_limit() {
    let many = STYLES_XML.replace("<xf/>", &"<xf/>".repeat(65_537));
    let mut book = workbook(&["styles.xml"], &[("xl/styles.xml", &many)]);
    let (part, _) = opened(&mut book, false);
    let Err(stop) = part else {
        panic!("not refused");
    };
    let refused = refused(stop);
    assert_eq!(refused.reason, OpRefusal::StyleItemsTooMany);
    assert_eq!(refused.hint, "cellFormats");
    assert_eq!(refused.extra.max, Some(65_536));
}

#[test]
fn an_error_of_the_styles_part_other_than_the_list_limits_is_the_engines_failure() {
    let mut book = workbook(&[], &[]);
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut open = Open {
        package: &mut book,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 7,
        op: "cell",
    };
    let stop = open.style_stop(StyleError::NoCellFormat { base: 3 }, None);
    assert!(matches!(stop, Stop::Failed(_)));
    let Stop::Failed(failure) = open.style_stop(StyleError::Io(long_error()), None) else {
        panic!("not failed");
    };
    assert_said_at_length(&failure, "reading or writing the styles part failed: ");
}

#[test]
fn each_kind_of_item_has_its_name_in_the_hint() {
    let kinds = [
        (StyleKind::CellFormat, "cellFormats"),
        (StyleKind::Font, "fonts"),
        (StyleKind::Fill, "fills"),
        (StyleKind::Border, "borders"),
        (StyleKind::NumberFormat, "numberFormats"),
    ];
    for (kind, name) in kinds {
        assert_eq!(item(kind), name);
    }
}

#[test]
fn the_built_in_part_that_cannot_be_read_under_the_limits_ends_the_session() {
    let mut book = workbook(&[], &[]);
    let mut limits = WriteLimits::default();
    limits.xml.max_depth = Limit::default_of(1);
    let mut diagnostics = Diagnostics::new();
    let mut open = Open {
        package: &mut book,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 7,
        op: "rows",
    };
    assert!(matches!(StylesPart::open(&mut open), Err(Stop::Closed)));
    assert!(diagnostics.has_errors());
}

#[test]
fn a_package_read_error_is_an_engine_failure_and_the_new_styles_part_is_a_styles_content_type() {
    let Stop::Failed(failure) = io_failure(PackageError::Io(long_error())) else {
        panic!("not failed");
    };
    assert_said_at_length(&failure, "reading the package failed: ");
    assert!(content_type().unwrap().as_str().ends_with("styles+xml"));
}

/// The name the built-in styles part of `package` is given.
fn given_name(package: &mut Book) -> String {
    let (part, _) = opened(package, false);
    let Ok(StylesPart::Blank { name, .. }) = part else {
        panic!("not the built-in part");
    };
    name.as_str().to_owned()
}

#[test]
fn the_built_in_part_is_named_after_a_name_no_part_of_the_package_has_letter_case_aside() {
    let mut free = workbook(&[], &[]);
    assert_eq!(given_name(&mut free), "/xl/styles.xml");
    // A part of the name that the workbook does not relate to as its styles.
    let mut taken = workbook(&[], &[("xl/styles.xml", STYLES_XML)]);
    assert_eq!(given_name(&mut taken), "/xl/styles2.xml");
    let parts = [("xl/Styles.XML", STYLES_XML), ("xl/STYLES2.xml", "<x/>")];
    let mut cased = workbook(&[], &parts);
    assert_eq!(given_name(&mut cased), "/xl/styles3.xml");
    // The Relationships part the styles part would have is a name too.
    let rels_part = [("xl/_rels/styles.xml.rels", "<Relationships/>")];
    let mut rels_taken = workbook(&[], &rels_part);
    assert_eq!(given_name(&mut rels_taken), "/xl/styles2.xml");
}

#[test]
fn the_cell_formats_of_the_workbooks_styles_part_are_counted_when_it_can_be_read() {
    let limits = WriteLimits::default();
    let mut has = workbook(&["styles.xml"], &[("xl/styles.xml", STYLES_XML)]);
    assert_eq!(StylesPart::count(&mut has, &limits), Some(1));
    let many = STYLES_XML.replace("<xf/>", &"<xf/>".repeat(7));
    let mut seven = workbook(&["styles.xml"], &[("xl/styles.xml", &many)]);
    assert_eq!(StylesPart::count(&mut seven, &limits), Some(7));
    let mut none = workbook(&[], &[]);
    assert_eq!(StylesPart::count(&mut none, &limits), Some(0));
}

#[test]
fn the_cell_formats_are_not_counted_for_a_styles_part_that_cannot_be_read_or_found() {
    let limits = WriteLimits::default();
    let mut broken = workbook(&["styles.xml"], &[("xl/styles.xml", "<styleSheet")]);
    assert_eq!(StylesPart::count(&mut broken, &limits), None);
    let parts = [("xl/styles.xml", STYLES_XML), ("xl/other.xml", STYLES_XML)];
    let mut unknown = workbook(&["styles.xml", "other.xml"], &parts);
    assert_eq!(StylesPart::count(&mut unknown, &limits), None);
    let bytes = package(&[("_rels/.rels", &main_rels())]);
    let opened = Package::open(
        std::io::Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    let mut no_workbook = opened.unwrap().unwrap();
    assert_eq!(StylesPart::count(&mut no_workbook, &limits), None);
}

#[test]
fn the_cell_formats_are_counted_under_the_xml_limits_of_the_session() {
    let mut limits = WriteLimits::default();
    let mut has = workbook(&["styles.xml"], &[("xl/styles.xml", STYLES_XML)]);
    assert_eq!(StylesPart::count(&mut has, &limits), Some(1));
    limits.xml.max_depth = Limit::default_of(1);
    assert_eq!(StylesPart::count(&mut has, &limits), None);
}
