//! The names of the declared styles: each is taken once, letter case
//! included; and the cell format a style is once an op uses it.

use super::{Styles, styled};
use crate::support::{main_rels, package, rel_of, rels};
use crate::write::arrays::DynamicArrays;
use crate::write::fields::OpFault;
use crate::write::stop::Stop;
use crate::write::styles_part::Open;
use xlsx_graft_diagnostics::{Diagnostics, OpReason};
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;

#[test]
fn a_name_is_declared_once_and_names_differing_in_letter_case_are_two_names() {
    let mut styles = Styles::default();
    assert_eq!(styles.declare("Head", Style::default()), Ok(()));
    assert_eq!(styles.declare("head", Style::default()), Ok(()));
    assert_eq!(
        styles.declare("Head", Style::number_format("0")),
        Err(OpFault::at(OpReason::StyleNameTaken, "/name", ""))
    );
}

/// A workbook that has no styles part.
fn without_styles() -> Package<std::io::Cursor<Vec<u8>>> {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let bytes = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        (
            "xl/_rels/workbook.xml.rels",
            &rels(&rel_of("rId1", sheet, "worksheets/sheet1.xml")),
        ),
        ("xl/worksheets/sheet1.xml", "<worksheet/>"),
    ]);
    let opened = Package::open(
        std::io::Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

/// The cell format the style `name` is, as `styles.resolve` finds it in
/// `package`.
fn resolve(
    styles: &mut Styles,
    package: &mut Package<std::io::Cursor<Vec<u8>>>,
    name: &str,
) -> Option<Option<u32>> {
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut open = Open {
        package,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 3,
        op: "rows",
    };
    styles.resolve(name, &mut open).ok()
}

fn counted(styles: &Styles, package: &mut Package<std::io::Cursor<Vec<u8>>>) -> Option<(u32, u32)> {
    let report = styles.report(package, &WriteLimits::default())?;
    Some((report.cell_formats, report.cell_formats_added))
}

#[test]
fn a_style_is_a_cell_format_once_used_and_the_same_one_every_time_after() {
    let mut styles = Styles::default();
    styles
        .declare("Money", Style::number_format("0.00"))
        .unwrap();
    styles
        .declare("Same", Style::number_format("0.00"))
        .unwrap();
    let mut package = without_styles();
    // No op used a style: the part the workbook has (none) is counted.
    assert_eq!(counted(&styles, &mut package), Some((0, 0)));
    assert_eq!(resolve(&mut styles, &mut package, "Nope"), Some(None));
    assert_eq!(counted(&styles, &mut package), Some((0, 0)));
    // The built-in part's cell format 0 and the one added are the workbook's
    // cell formats, and the workbook had none.
    assert_eq!(resolve(&mut styles, &mut package, "Money"), Some(Some(1)));
    assert_eq!(resolve(&mut styles, &mut package, "Money"), Some(Some(1)));
    assert_eq!(resolve(&mut styles, &mut package, "Same"), Some(Some(1)));
    assert_eq!(counted(&styles, &mut package), Some((2, 2)));
}

#[test]
fn the_cell_formats_of_a_styles_part_the_workbook_has_are_counted_with_those_added() {
    let mut styles = Styles::default();
    styles
        .declare("Money", Style::number_format("0.00"))
        .unwrap();
    let with = |xfs: usize| {
        let styles_xml = format!(
            r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="{xfs}">{}</cellXfs></styleSheet>"#,
            "<xf/>".repeat(xfs)
        );
        let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
        let kinds = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
        let relationships = rels(&format!(
            "{}{}",
            rel_of(
                "rId1",
                &format!("{kinds}worksheet"),
                "worksheets/sheet1.xml"
            ),
            rel_of("rId2", &format!("{kinds}styles"), "styles.xml")
        ));
        let bytes = package(&[
            ("_rels/.rels", &main_rels()),
            ("xl/workbook.xml", book),
            ("xl/_rels/workbook.xml.rels", &relationships),
            ("xl/worksheets/sheet1.xml", "<worksheet/>"),
            ("xl/styles.xml", &styles_xml),
        ]);
        let opened = Package::open(
            std::io::Cursor::new(bytes),
            &Limits::default(),
            &mut Diagnostics::new(),
        );
        opened.unwrap().unwrap()
    };
    let mut package = with(3);
    assert_eq!(counted(&styles, &mut package), Some((3, 0)));
    assert_eq!(resolve(&mut styles, &mut package, "Money"), Some(Some(3)));
    assert_eq!(counted(&styles, &mut package), Some((4, 1)));
}

#[test]
fn a_style_used_in_a_strict_workbook_with_no_styles_part_is_refused_and_adds_no_cell_format() {
    let mut styles = Styles::default();
    styles
        .declare("Money", Style::number_format("0.00"))
        .unwrap();
    let mut package = without_styles();
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut open = Open {
        package: &mut package,
        strict: true,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 3,
        op: "cell",
    };
    assert!(styles.resolve("Money", &mut open).is_err());
    // The styles part was not opened, so the part of the workbook is counted.
    assert_eq!(counted(&styles, &mut package), Some((0, 0)));
}

/// A workbook whose workbook part cannot be read, so each read of it
/// pushes a diagnostic.
fn unreadable_workbook() -> Package<std::io::Cursor<Vec<u8>>> {
    let bytes = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", "<workbook"),
    ]);
    let opened = Package::open(
        std::io::Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

/// How many diagnostics reading the numbers of `formulas` dynamic array
/// formulas of an op leaves, from an `unreadable_workbook` whose first read
/// ends the op.
fn diagnostics_after(formulas: usize) -> usize {
    let mut package = unreadable_workbook();
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let open = Open {
        package: &mut package,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 3,
        op: "rows",
    };
    let outcome = styled(
        (&mut Styles::default(), &mut DynamicArrays::default()),
        open,
        true,
        |lookups| {
            for _ in 0..formulas {
                assert_eq!((lookups.dynamic_array)().get(), 1);
            }
            Ok::<(), Stop>(())
        },
    );
    assert!(matches!(outcome, Err(Stop::Closed)));
    diagnostics.finish().len()
}

#[test]
fn after_the_metadata_failed_the_next_formula_of_the_op_does_not_read_the_workbook_again() {
    let once = diagnostics_after(1);
    assert!(once > 0);
    assert_eq!(diagnostics_after(3), once);
}
