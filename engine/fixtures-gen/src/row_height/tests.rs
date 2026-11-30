//! The workbooks `row-height` writes, read back: the text of each worksheet,
//! styles and theme part, the values `xlsx-graft-read` finds, and the command
//! lines and failures `run` returns an error for.

use super::{BOOKS, THEME, part};
use crate::tests::Refuses;
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits as PackageLimits, ZipArchive, ZipLimits};
use xlsx_graft_read::{Book, ReadLimits, Row as ReadRow, Value};
use xlsx_graft_spool::TempFiles;
use xlsx_graft_write::blank::{self, DefaultFont};

/// The file names of the eleven workbooks, in the order they are written.
const NAMES: [&str; 11] = [
    "01-auto.xlsx",
    "02-default-15.xlsx",
    "03-custom-20.xlsx",
    "04-custom-30.xlsx",
    "05-dy-descent.xlsx",
    "06-known-fonts.xlsx",
    "07-calibri-cell-font.xlsx",
    "08-ms-gothic.xlsx",
    "09-arial-10.xlsx",
    "10-theme.xlsx",
    "11-sheet-views.xlsx",
];

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const X14AC: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac";
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// Runs `row-height` into `dir`, returning what it printed.
fn write_books(dir: &Path) -> String {
    let mut out = Vec::new();
    run(&args(&[Path::new("row-height"), dir]), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The text of the entry `name` of the workbook at `path`, `None` when it
/// has no such entry.
fn part_text(path: &Path, name: &str) -> Option<String> {
    let bytes = fs::read(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let mut archive = ZipArchive::open(Cursor::new(bytes), &ZipLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = (archive.entries().iter()).position(|entry| entry.name() == name.as_bytes())?;
    let mut entry = archive
        .open_entry(index, &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    assert!(diagnostics.records().is_empty());
    Some(text)
}

/// The strings of column A of the first sheet, and the codes of the
/// diagnostics reading gave.
fn read_back(path: &Path) -> (Vec<String>, Vec<String>) {
    let bytes = fs::read(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let book = Book::open(
        Cursor::new(bytes),
        &PackageLimits::default(),
        &ReadLimits::default(),
        &mut TempFiles::new(),
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    assert_eq!(book.sheets().len(), 1);
    let mut read_rows = book.rows(0).unwrap();
    let mut row = ReadRow::new();
    let mut values = Vec::new();
    while read_rows.next_row(&mut row, &mut diagnostics).unwrap() {
        match row.values().next().unwrap() {
            Value::String(text) => values.push(text.to_string()),
            other => values.push(format!("unexpected {other:?}")),
        }
    }
    let codes = (diagnostics.records().iter())
        .map(|r| r.diagnostic.code().as_str().to_owned())
        .collect();
    (values, codes)
}

/// The worksheet part the design gives: `format` is the attributes of
/// `sheetFormatPr` (none for no element), `dy` whether the rows and the
/// element have `x14ac:dyDescent`, `a1` the attribute of A1's cell, and `h`
/// the height of row 2.
fn sheet(format: Option<&str>, dy: bool, a1: &str, h: &str) -> String {
    sheet_with(format, dy, a1, h, false)
}

/// As [`sheet`], with a `sheetViews` after the `dimension` when `views`.
fn sheet_with(format: Option<&str>, dy: bool, a1: &str, h: &str, views: bool) -> String {
    let mut text = String::from(DECLARATION);
    text.push_str(&format!("<worksheet xmlns=\"{MAIN}\" xmlns:r=\"{R}\""));
    if dy {
        text.push_str(&format!(
            " xmlns:mc=\"{MC}\" xmlns:x14ac=\"{X14AC}\" mc:Ignorable=\"x14ac\""
        ));
    }
    text.push_str(">\n<dimension ref=\"A1:A2\"/>\n");
    if views {
        text.push_str("<sheetViews><sheetView workbookViewId=\"0\"/></sheetViews>\n");
    }
    let descent = if dy { " x14ac:dyDescent=\"0.4\"" } else { "" };
    if let Some(format) = format {
        text.push_str(&format!("<sheetFormatPr {format}{descent}/>\n"));
    }
    text.push_str(&format!(
        "<sheetData>\n<row r=\"1\"{descent}><c r=\"A1\"{a1} t=\"inlineStr\"><is><t>auto height</t></is></c></row>\n"
    ));
    text.push_str(&format!(
        "<row r=\"2\" ht=\"{h}\" customHeight=\"1\"{descent}><c r=\"A2\" t=\"inlineStr\"><is><t>height {h}</t></is></c></row>\n</sheetData></worksheet>"
    ));
    text
}

/// The expected worksheet part of each workbook, in order.
fn sheets() -> [String; 11] {
    let custom = |h: &str| Some(format!("defaultRowHeight=\"{h}\" customHeight=\"1\""));
    let c20 = custom("20");
    [
        sheet(None, false, "", "20"),
        sheet(Some("defaultRowHeight=\"15\""), false, "", "15"),
        sheet(c20.as_deref(), false, "", "20"),
        sheet(custom("30").as_deref(), false, "", "30"),
        sheet(c20.as_deref(), true, "", "20"),
        sheet(c20.as_deref(), true, "", "20"),
        sheet(c20.as_deref(), false, " s=\"1\"", "20"),
        sheet(c20.as_deref(), false, "", "20"),
        sheet(c20.as_deref(), false, "", "20"),
        sheet(c20.as_deref(), false, "", "20"),
        sheet_with(c20.as_deref(), false, "", "20", true),
    ]
}

/// The font of each workbook's Normal style, in order.
const FONTS: [(&str, f64); 11] = [
    ("Yu Gothic", 11.0),
    ("Yu Gothic", 11.0),
    ("Yu Gothic", 11.0),
    ("Yu Gothic", 11.0),
    ("Yu Gothic", 11.0),
    ("Yu Gothic", 11.0),
    ("Calibri", 11.0),
    ("MS Gothic", 11.0),
    ("Arial", 10.0),
    ("Yu Gothic", 11.0),
    ("Yu Gothic", 11.0),
];

#[test]
fn run_prints_the_path_of_each_workbook_written_in_order_into_a_directory_it_creates() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("nested").join("row-height");
    let printed = write_books(&nested);
    let expected: String = NAMES
        .iter()
        .map(|name| format!("{}\n", nested.join(name).display()))
        .collect();
    assert_eq!(printed, expected);
    assert_eq!(BOOKS.len(), NAMES.len());
}

#[test]
fn run_returns_a_usage_error_for_no_directory_and_for_two() {
    for words in [vec!["row-height"], vec!["row-height", "a", "b"]] {
        let words: Vec<OsString> = words.into_iter().map(OsString::from).collect();
        let error = run(&words, &mut Vec::new()).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage));
        assert_eq!(error.exit_status(), 2);
    }
}

#[test]
fn each_worksheet_part_is_the_worksheet_of_the_design() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    for (name, expected) in NAMES.iter().zip(sheets()) {
        let text = part_text(&dir.path().join(name), "xl/worksheets/sheet1.xml");
        assert_eq!(text.as_deref(), Some(expected.as_str()), "{name}");
    }
    // Checks the expected table `sheets()`: only the workbook 11 has a
    // `sheetViews`, so the workbooks 1 to 10 stay as they are to be compared
    // with it.
    for (index, expected) in sheets().iter().enumerate() {
        assert_eq!(expected.contains("<sheetViews>"), index == 10, "{index}");
    }
    assert!(sheets()[10].contains(
        "<dimension ref=\"A1:A2\"/>\n<sheetViews><sheetView workbookViewId=\"0\"/></sheetViews>\n<sheetFormatPr "
    ));
    let first = sheets()[0].clone();
    assert!(first.contains("<dimension ref=\"A1:A2\"/>\n<sheetData>\n<row r=\"1\">"));
    assert!(!first.contains("sheetFormatPr"));
    let fifth = sheets()[4].clone();
    assert!(fifth.contains(
        "<sheetFormatPr defaultRowHeight=\"20\" customHeight=\"1\" x14ac:dyDescent=\"0.4\"/>"
    ));
    assert!(fifth.contains("<row r=\"2\" ht=\"20\" customHeight=\"1\" x14ac:dyDescent=\"0.4\">"));
}

#[test]
fn the_styles_part_is_the_blank_one_except_in_the_workbooks_six_seven_and_ten() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    let header = "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"";
    let rest = concat!(
        "<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>",
        "<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>",
        "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>",
    );
    let xf = "<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>";
    let tail = "<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>";
    let ignorable = format!(" xmlns:mc=\"{MC}\" xmlns:x14ac=\"{X14AC}\" mc:Ignorable=\"x14ac\"");
    let expected_six = format!(
        "{DECLARATION}{header}{ignorable}><fonts count=\"1\" x14ac:knownFonts=\"1\"><font><sz val=\"11\"/><name val=\"Yu Gothic\"/></font></fonts>{rest}<cellXfs count=\"1\">{xf}</cellXfs>{tail}"
    );
    let expected_seven = format!(
        "{DECLARATION}{header}><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><sz val=\"11\"/><name val=\"Yu Gothic\"/></font></fonts>{rest}<cellXfs count=\"2\">{xf}<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs>{tail}"
    );
    let expected_ten = format!(
        "{DECLARATION}{header}><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Yu Gothic\"/><scheme val=\"minor\"/></font></fonts>{rest}<cellXfs count=\"1\">{xf}</cellXfs>{tail}"
    );
    for (index, name) in NAMES.iter().enumerate() {
        let text = part_text(&dir.path().join(name), "xl/styles.xml").unwrap();
        let expected = match index {
            5 => expected_six.clone(),
            6 => expected_seven.clone(),
            9 => expected_ten.clone(),
            _ => blank::styles(&DefaultFont::new(FONTS[index].0, FONTS[index].1).unwrap()),
        };
        assert_eq!(text, expected, "{name}");
    }
}

#[test]
fn only_the_workbook_ten_has_a_theme_part_with_its_content_type_and_relationship() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    for (index, name) in NAMES.iter().enumerate() {
        let path = dir.path().join(name);
        let theme = part_text(&path, "xl/theme/theme1.xml");
        let types = part_text(&path, "[Content_Types].xml").unwrap();
        let rels = part_text(&path, "xl/_rels/workbook.xml.rels").unwrap();
        let override_ = "<Override PartName=\"/xl/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>";
        let relationship = "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"theme/theme1.xml\"";
        if index == 9 {
            assert_eq!(theme.as_deref(), Some(THEME));
            assert!(types.contains(override_), "{types}");
            assert!(rels.contains(relationship), "{rels}");
        } else {
            assert_eq!(theme, None, "{name}");
            assert!(!types.contains("theme"), "{name}");
            assert!(!rels.contains("theme"), "{name}");
        }
    }
}

#[test]
fn the_theme_has_twelve_colours_three_of_each_fill_list_and_yu_gothic_for_both_fonts() {
    assert!(THEME.starts_with(&format!("{DECLARATION}<a:theme ")));
    assert!(THEME.ends_with("</a:theme>"));
    for colour in [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ] {
        assert_eq!(
            THEME.matches(&format!("<a:{colour}>")).count(),
            1,
            "{colour}"
        );
    }
    for list in [
        "fillStyleLst",
        "lnStyleLst",
        "effectStyleLst",
        "bgFillStyleLst",
    ] {
        let start = THEME.find(&format!("<a:{list}>")).unwrap();
        let end = THEME.find(&format!("</a:{list}>")).unwrap();
        let body = &THEME[start..end];
        let children = match list {
            "lnStyleLst" => body.matches("<a:ln ").count(),
            "effectStyleLst" => body.matches("<a:effectStyle>").count(),
            _ => body.matches("<a:solidFill>").count() + body.matches("<a:gradFill").count(),
        };
        assert_eq!(children, 3, "{list}");
    }
    for font in ["majorFont", "minorFont"] {
        let start = THEME.find(&format!("<a:{font}>")).unwrap();
        let end = THEME.find(&format!("</a:{font}>")).unwrap();
        let body = &THEME[start..end];
        assert!(body.starts_with(&format!(
            "<a:{font}><a:latin typeface=\"Yu Gothic\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>"
        )));
        assert!(body.contains("<a:font script=\"Jpan\" typeface=\"Yu Gothic\"/>"));
    }
}

#[test]
fn each_workbook_opens_without_a_diagnostic_and_has_the_values_of_rows_one_and_two() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    let heights = [
        "20", "15", "20", "30", "20", "20", "20", "20", "20", "20", "20",
    ];
    for (name, height) in NAMES.iter().zip(heights) {
        let (values, codes) = read_back(&dir.path().join(name));
        assert_eq!(
            values,
            ["auto height".to_owned(), format!("height {height}")]
        );
        assert!(codes.is_empty(), "{name}: {codes:?}");
    }
}

#[test]
fn run_returns_an_io_error_for_a_directory_that_is_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    File::create(&file).unwrap();
    let error = run(&args(&[Path::new("row-height"), &file]), &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Io { path, .. } if *path == file));
    assert_eq!(error.exit_status(), 1);
}

#[test]
fn run_returns_a_row_height_error_for_a_workbook_that_cannot_be_written_to_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join(NAMES[0]);
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("file"), b"x").unwrap();
    let error = run(
        &args(&[Path::new("row-height"), dir.path()]),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(matches!(&error, FixturesGenError::RowHeight { path, .. } if *path == taken));
    assert_eq!(error.exit_status(), 1);
    assert!(
        error
            .to_string()
            .starts_with(&format!("{}: ", taken.display()))
    );
}

#[test]
fn run_returns_an_output_error_when_writing_a_path_to_the_output_fails() {
    let dir = tempfile::tempdir().unwrap();
    let error = run(&args(&[Path::new("row-height"), dir.path()]), &mut Refuses).unwrap_err();
    assert!(matches!(error, FixturesGenError::Output(_)));
}

#[test]
fn part_gives_the_name_of_a_part_or_an_error_that_starts_with_the_name_it_was_given() {
    assert_eq!(part("/xl/styles.xml").unwrap().as_str(), "/xl/styles.xml");
    assert!(
        part("xl/styles.xml")
            .unwrap_err()
            .to_string()
            .starts_with("xl/styles.xml: ")
    );
}
