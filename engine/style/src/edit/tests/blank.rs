//! [`StylesEdit::blank`]: the styles part of a workbook that has none. It
//! reads the same state as the built-in workbook's styles text, writes that
//! text with what was added, and is added to a package that has no styles
//! part.

use super::{read, rewritten};
use crate::{
    Font, STYLES_CONTENT_TYPE, STYLES_RELATIONSHIP_TYPE, Style, StyleError, StyleLimits, StylesEdit,
};
use std::io::{self, Cursor, Write};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, Limits, Package, PartName, Target};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::blank::{self, DefaultFont};
use xlsx_graft_write::{
    DeflateWriter, Link, LinkSource, PackageEdit, PartWriter, WriteError, WriteLimits, ZipWriter,
};

/// The text of the built-in workbook's styles part for the default font.
fn text() -> String {
    blank::styles(&DefaultFont::default())
}

/// A style that is bold.
fn bold() -> Style {
    Style {
        font: Some(Font {
            bold: Some(true),
            ..Font::default()
        }),
        ..Style::default()
    }
}

/// The text `part` writes.
fn written(part: &mut dyn PartWriter) -> String {
    let mut out = Vec::new();
    part.write(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// A writer that fails on every write.
struct Full;

impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("the disk is full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn blank_is_the_same_state_as_reading_the_built_in_styles_text() {
    let text = text();
    let mut blank = StylesEdit::blank(&StyleLimits::default()).unwrap();
    let mut read = read(&text);
    let index = blank.edit_mut().cell_format(0, &bold()).unwrap();
    assert_eq!(index, read.cell_format(0, &bold()).unwrap());
    assert_eq!(rewritten(blank.edit(), &text), rewritten(&read, &text));
}

#[test]
fn blank_is_refused_under_limits_the_built_in_text_does_not_fit() {
    let limits = StyleLimits {
        max_items_read: 0,
        ..StyleLimits::default()
    };
    match StylesEdit::blank(&limits) {
        Err(StyleError::TooMany { limit: 0, .. }) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_blank_that_nothing_was_added_to_is_written_as_the_built_in_text() {
    let mut blank = StylesEdit::blank(&StyleLimits::default()).unwrap();
    assert_eq!(written(&mut blank), text());
}

#[test]
fn a_blank_with_a_cell_format_added_is_written_with_its_font_and_cell_format() {
    let mut blank = StylesEdit::blank(&StyleLimits::default()).unwrap();
    assert_eq!(blank.edit_mut().cell_format(0, &bold()).unwrap(), 1);
    let out = written(&mut blank);
    assert!(out.contains(r#"<fonts count="2">"#), "{out}");
    assert!(out.contains(r#"<cellXfs count="2">"#), "{out}");
    assert!(
        out.contains(
            r#"<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>"#
        ),
        "{out}"
    );
}

#[test]
fn blank_styles_returns_write_error_io_when_the_output_fails() {
    let mut blank = StylesEdit::blank(&StyleLimits::default()).unwrap();
    let error = blank.write(&mut Full).unwrap_err();
    assert!(matches!(error, WriteError::Io(_)), "{error:?}");
}

/// A workbook with one sheet and no styles part, as a zip.
fn without_styles() -> Vec<u8> {
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let rels = "http://schemas.openxmlformats.org/package/2006/relationships";
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let parts = [
        (
            "[Content_Types].xml",
            concat!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
                r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
                r#"<Default Extension="xml" ContentType="application/xml"/>"#,
                r#"<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>"#,
                r#"<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
                "</Types>",
            )
            .to_owned(),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="{rels}"><Relationship Id="rId1" Type="{kind}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/workbook.xml",
            format!(
                r#"<workbook xmlns="{main}" xmlns:r="{kind}"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            format!(
                r#"<Relationships xmlns="{rels}"><Relationship Id="rId1" Type="{kind}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            format!(r#"<worksheet xmlns="{main}"><sheetData/></worksheet>"#),
        ),
    ];
    let mut zip = ZipWriter::new(Vec::new());
    for (name, xml) in parts {
        let mut spools = MemorySpools;
        let mut content = DeflateWriter::new(&mut spools, u64::MAX);
        content.write_all(xml.as_bytes()).unwrap();
        zip.write_deflated(name.as_bytes(), content.finish().unwrap())
            .unwrap();
    }
    zip.finish().unwrap()
}

#[test]
fn a_workbook_without_a_styles_part_gets_a_cell_format_and_the_styles_part_added() {
    let mut diagnostics = Diagnostics::new();
    let package = Package::open(
        Cursor::new(without_styles()),
        &Limits::default(),
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    let mut blank = StylesEdit::blank(&StyleLimits::default()).unwrap();
    let index = blank.edit_mut().cell_format(0, &bold()).unwrap();
    assert_eq!(index, 1);
    let workbook = PartName::parse("/xl/workbook.xml").unwrap();
    let mut edit = PackageEdit::new(package);
    let id = edit
        .add(
            PartName::parse("/xl/styles.xml").unwrap(),
            ContentType::parse(STYLES_CONTENT_TYPE).unwrap(),
            Box::new(blank),
            Some(Link {
                source: LinkSource::Part(workbook),
                rel_type: STYLES_RELATIONSHIP_TYPE.to_owned(),
            }),
        )
        .unwrap();
    assert_eq!(id.as_deref(), Some("rId2"));
    let bytes = edit
        .finish(
            Vec::new(),
            &mut MemorySpools,
            &WriteLimits::default(),
            &mut diagnostics,
        )
        .unwrap()
        .unwrap();
    assert!(diagnostics.records().is_empty());

    let mut diagnostics = Diagnostics::new();
    let mut package = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    assert!(diagnostics.records().is_empty());
    let target = {
        let book = package.part("/xl/workbook.xml").unwrap();
        let styles: Vec<_> = (book.relationships().iter())
            .filter(|relationship| relationship.rel_type() == STYLES_RELATIONSHIP_TYPE)
            .collect();
        assert_eq!(styles.len(), 1);
        let Target::Internal(target) = styles[0].target() else {
            panic!("{:?}", styles[0].target());
        };
        *target
    };
    assert_eq!(package.parts()[target].name().as_str(), "/xl/styles.xml");
    let part = package
        .read_xml_part(
            target,
            StyleLimits::default().xml.max_bytes,
            &mut diagnostics,
        )
        .unwrap()
        .unwrap();
    let part = String::from_utf8(part).unwrap();
    assert!(part.contains(r#"<cellXfs count="2">"#), "{part}");
    assert!(part.contains(r#"fontId="1""#), "{part}");
}
