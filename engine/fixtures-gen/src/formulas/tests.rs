//! `formulas` over small workbooks: the table of formulas, what it writes
//! into the first sheet, the other-applications copy, and the workbooks and
//! folders it skips or refuses. The comparison of the whole of the twelve
//! cells is in `tests/formulas/main.rs`, which reads the workbooks back.

use super::cells::{ENTRIES, Shape};
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::formula::prepare;
use xlsx_graft_write::{DeflateWriter, ZipWriter};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const APP: &str = "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";

/// The parts of a workbook of one sheet, `Sheet 1`, whose part is `kind` and
/// whose text is `xml`, with a `docProps/app.xml` of the Application
/// `Microsoft Excel` and a calcChain part.
fn parts(kind: &str, xml: &str) -> Vec<(String, String)> {
    let types = concat!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
        r#"<Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/>"#,
        r#"<Override PartName="/xl/calcChain.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml"/>"#,
        r#"</Types>"#,
    );
    let main = format!(
        r#"<Relationship Id="rId1" Type="{TYPES}/officeDocument" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="{TYPES}/extended-properties" Target="docProps/app.xml"/>"#
    );
    let sheet = format!(
        r#"<Relationship Id="rId1" Type="{TYPES}/{kind}" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{TYPES}/calcChain" Target="calcChain.xml"/>"#
    );
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{TYPES}"><sheets><sheet name="Sheet 1" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let app = format!(
        r#"<Properties xmlns="{APP}"><Application>Microsoft Excel</Application></Properties>"#
    );
    let chain = format!(r#"<calcChain xmlns="{NS}"><c r="A1" i="1"/></calcChain>"#);
    vec![
        ("[Content_Types].xml".to_owned(), types.to_owned()),
        (
            "_rels/.rels".to_owned(),
            format!(r#"<Relationships xmlns="{RELS}">{main}</Relationships>"#),
        ),
        ("xl/workbook.xml".to_owned(), book),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            format!(r#"<Relationships xmlns="{RELS}">{sheet}</Relationships>"#),
        ),
        ("xl/worksheets/sheet1.xml".to_owned(), xml.to_owned()),
        ("xl/calcChain.xml".to_owned(), chain),
        ("docProps/app.xml".to_owned(), app),
    ]
}

/// A worksheet whose `sheetData` holds a formula cell `A1` with a cached value.
fn worksheet() -> String {
    format!(
        r#"<worksheet xmlns="{NS}"><sheetData><row r="1"><c r="A1" t="str"><f>CONCAT("x","y")</f><v>xy</v></c></row></sheetData></worksheet>"#
    )
}

/// The zip that holds `parts`.
fn zip(parts: &[(String, String)]) -> Vec<u8> {
    let mut spools = MemorySpools;
    let mut zip = ZipWriter::new(Vec::new());
    for (name, xml) in parts {
        let mut content = DeflateWriter::new(&mut spools, 1 << 20);
        content.write_all(xml.as_bytes()).unwrap();
        let content = content.finish().unwrap();
        zip.write_deflated(name.as_bytes(), content).unwrap();
    }
    zip.finish().unwrap()
}

/// What `formulas` printed for a folder holding `book.xlsx` of `parts`, and
/// the folder it wrote to.
fn formulas_of(parts: &[(String, String)]) -> (String, tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("book.xlsx"), zip(parts)).unwrap();
    let to = dir.path().join("to");
    let mut out = Vec::new();
    formulas(&from, &to, &mut out).unwrap();
    (String::from_utf8(out).unwrap(), dir, to)
}

fn formulas(from: &Path, to: &Path, out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let args: Vec<OsString> = vec!["formulas".into(), from.into(), to.into()];
    run(&args, out)
}

/// The text of the part `name` of the workbook at `path`.
fn part_text(path: &Path, name: &str) -> String {
    let file = std::fs::File::open(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let mut package = Package::open(file, &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = (package.parts().iter())
        .position(|part| part.name().as_str() == name)
        .unwrap();
    let limit = xlsx_graft_diagnostics::Limit::default_of(1 << 28);
    let text = package
        .read_xml_part(index, limit, &mut diagnostics)
        .unwrap()
        .unwrap();
    String::from_utf8(text).unwrap()
}

/// The name of the only worksheet part of the workbook at `path`.
fn worksheet_part(path: &Path) -> String {
    let file = std::fs::File::open(path).unwrap();
    let package = Package::open(file, &Limits::default(), &mut Diagnostics::new())
        .unwrap()
        .unwrap();
    let names: Vec<&str> = (package.parts().iter())
        .map(|part| part.name().as_str())
        .filter(|name| name.starts_with("/xl/worksheets/"))
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    names[0].to_owned()
}

/// Whether the workbook at `path` has the part `name`.
fn has_part(path: &Path, name: &str) -> bool {
    let file = std::fs::File::open(path).unwrap();
    let package = Package::open(file, &Limits::default(), &mut Diagnostics::new())
        .unwrap()
        .unwrap();
    (package.parts().iter()).any(|part| part.name().as_str() == name)
}

#[test]
fn the_entries_are_the_twelve_cells_and_those_that_spill_are_spill_except_aa2010_which_is_array() {
    let cells: Vec<&str> = ENTRIES.iter().map(|entry| entry.at).collect();
    let expected: Vec<String> = (2000..2012).map(|row| format!("AA{row}")).collect();
    assert_eq!(cells, expected);
    for entry in &ENTRIES {
        let spills = prepare(entry.formula).unwrap().spills;
        // `formulas` writes every formula that `prepare` says may spill as a
        // dynamic array formula, except the one in AA2010, which it writes as
        // an array formula; it writes every other formula as an ordinary one.
        let expected = match entry.at {
            "AA2010" => matches!(entry.shape, Shape::Array("AC2010")),
            _ if spills => matches!(entry.shape, Shape::Spill(_)),
            _ => entry.shape == Shape::Plain,
        };
        assert!(expected, "{}", entry.at);
    }
}

#[test]
fn a_workbook_is_written_with_the_formulas_and_an_other_apps_copy() {
    let (out, _dir, to) = formulas_of(&parts("worksheet", &worksheet()));
    let path = |name: &str| format!("{}\n", to.join(name).display());
    let expected = [
        "formulas-new.xlsx",
        "formulas-new-other-apps.xlsx",
        "book-formulas.xlsx",
        "book-other-apps.xlsx",
    ]
    .map(path)
    .concat();
    assert_eq!(out, expected);
    let with = to.join("book-formulas.xlsx");
    let sheet = part_text(&with, "/xl/worksheets/sheet1.xml");
    assert!(sheet.contains(r#"<c r="A1" t="str"><f>CONCAT("x","y")</f><v>xy</v></c>"#));
    assert!(sheet.contains(
        r#"<c r="AA2000" cm="1"><f t="array" ref="AA2000:AC2000">_xlfn.SEQUENCE(1,3)</f><v>1</v></c>"#
    ));
    assert!(sheet.contains(
        r#"<c r="AA2010"><f t="array" ref="AA2010:AC2010">AA2000:AC2000*2</f><v>2</v></c>"#
    ));
    let book = part_text(&with, "/xl/workbook.xml");
    assert!(book.contains(r#"fullCalcOnLoad="1""#), "{book}");
    assert!(!has_part(&with, "/xl/calcChain.xml"));
    assert!(part_text(&with, "/docProps/app.xml").contains("<Application>Microsoft Excel<"));

    let other = to.join("book-other-apps.xlsx");
    let sheet = part_text(&other, "/xl/worksheets/sheet1.xml");
    assert!(
        sheet.contains(r#"<c r="A1"><f>CONCAT("x","y")</f></c>"#),
        "{sheet}"
    );
    assert!(sheet.contains(r#"<c r="AA2008"><f>_xlfn.CONCAT("a","b")</f></c>"#));
    assert!(part_text(&other, "/docProps/app.xml").contains("<Application>xlsx-graft<"));
}

#[test]
fn the_new_workbook_has_one_worksheet_with_the_formulas() {
    let (_, _dir, to) = formulas_of(&parts("worksheet", &worksheet()));
    let new = to.join("formulas-new.xlsx");
    let sheet = part_text(&new, &worksheet_part(&new));
    assert!(sheet.contains(
        r#"<c r="AA2006" cm="1"><f t="array" ref="AA2006">_xlfn.LAMBDA(_xlpm.x,_xlop.y,IF(_xlfn.ISOMITTED(_xlpm.y),_xlpm.x,_xlpm.x+_xlpm.y))(5)</f><v>5</v></c>"#
    ));
    assert!(part_text(&new, "/xl/metadata.xml").contains("XLDAPR"));
}

#[test]
fn a_first_sheet_that_is_not_a_worksheet_skips_the_workbook() {
    let (out, _dir, to) = formulas_of(&parts("chartsheet", "<chartsheet/>"));
    let from = to.parent().unwrap().join("from").join("book.xlsx");
    assert!(
        out.contains(&format!("skipped {}: the first sheet", from.display())),
        "{out}"
    );
    assert!(!to.join("book-formulas.xlsx").exists());
    assert!(!to.join("book-other-apps.xlsx").exists());
    // The new workbook is still written.
    assert!(to.join("formulas-new-other-apps.xlsx").exists());
}

#[test]
fn a_workbook_that_is_skipped_removes_the_two_workbooks_a_previous_run_left() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    let to = dir.path().join("to");
    std::fs::create_dir(&from).unwrap();
    std::fs::create_dir(&to).unwrap();
    std::fs::write(
        from.join("book.xlsx"),
        zip(&parts("chartsheet", "<chartsheet/>")),
    )
    .unwrap();
    std::fs::write(to.join("book-formulas.xlsx"), b"old").unwrap();
    std::fs::write(to.join("book-other-apps.xlsx"), b"old").unwrap();
    formulas(&from, &to, &mut Vec::new()).unwrap();
    assert!(!to.join("book-formulas.xlsx").exists());
    assert!(!to.join("book-other-apps.xlsx").exists());
}

#[test]
fn a_skipped_workbook_whose_previous_copy_cannot_be_removed_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    let to = dir.path().join("to");
    std::fs::create_dir(&from).unwrap();
    std::fs::create_dir_all(to.join("book-formulas.xlsx")).unwrap();
    std::fs::write(from.join("book.xlsx"), b"not a zip").unwrap();
    let result = formulas(&from, &to, &mut Vec::new());
    match result {
        Err(FixturesGenError::Io { path, .. }) => {
            assert_eq!(path, to.join("book-formulas.xlsx"));
        }
        other => panic!("expected an Io error, got {other:?}"),
    }
}

#[test]
fn a_file_that_is_not_a_workbook_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("book.xlsx"), b"not a zip").unwrap();
    let mut out = Vec::new();
    formulas(&from, &dir.path().join("to"), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.contains(&format!("skipped {}: ", from.join("book.xlsx").display())),
        "{out}"
    );
}

#[test]
fn a_folder_that_is_not_there_and_wrong_arguments_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let result = formulas(&missing, &dir.path().join("to"), &mut Vec::new());
    assert!(matches!(result, Err(FixturesGenError::Io { .. })));
    let args: Vec<OsString> = vec!["formulas".into(), dir.path().into()];
    let result = run(&args, &mut Vec::new());
    assert!(matches!(result, Err(FixturesGenError::Usage)));
}
