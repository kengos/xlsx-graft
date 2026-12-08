//! Tests for `metadata::dynamic_array`, on workbooks built in memory and the
//! workbooks of `fixtures/`: `absent` covers a workbook with no metadata
//! part (the part is added) and the relationships that give no part to
//! read, `existing` the metadata parts that already say what a dynamic
//! array's cell needs, or are given what they lack, `unreadable` the parts
//! that cannot be read, `scan` the counting rules of the scan on their own,
//! `walk` which elements and nesting the scan reads and `insert` the
//! rewriter on its own, and `array` `DynamicArray`, the two halves of
//! `dynamic_array` one at a time.

mod absent;
mod array;
mod existing;
mod insert;
mod scan;
mod unreadable;
mod walk;

use super::dynamic_array;
use crate::tests::{open, read};
use crate::{PackageEdit, WriteError, WriteLimits};
use std::io::Cursor;
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, ZipArchive, ZipLimits};
use xlsx_graft_spool::MemorySpools;

pub(super) const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(super) const STRICT: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
pub(super) const XDA: &str = "http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray";
pub(super) const KIND: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata";
pub(super) const STRICT_KIND: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/sheetMetadata";
pub(super) const MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const STRICT_R: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

/// A workbook to build: the folder of its workbook part, whether it is
/// Strict, the relationships of the workbook part besides the one to its
/// sheet, and the parts besides the workbook and the sheet (name relative to
/// the folder, and text; each has an `Override` of the sheet metadata type).
pub(super) struct Book<'a> {
    pub(super) folder: &'a str,
    pub(super) strict: bool,
    pub(super) rels: String,
    pub(super) parts: Vec<(&'a str, String)>,
}

impl Book<'_> {
    /// A workbook with no relationship to a metadata part.
    pub(super) fn bare() -> Book<'static> {
        Book {
            folder: "xl/",
            strict: false,
            rels: String::new(),
            parts: Vec::new(),
        }
    }

    /// A workbook whose relationship of the sheet metadata type targets
    /// `metadata.xml`, a part that holds `text`.
    pub(super) fn with(text: &str) -> Book<'static> {
        let mut book = Self::bare();
        book.rels = format!(r#"<Relationship Id="rId9" Type="{KIND}" Target="metadata.xml"/>"#);
        book.parts.push(("metadata.xml", text.to_owned()));
        book
    }

    /// The zip of the workbook, every entry stored.
    pub(super) fn zip(&self) -> Vec<u8> {
        let (ns, r) = if self.strict {
            (STRICT, STRICT_R)
        } else {
            (MAIN, R)
        };
        let folder = self.folder;
        let workbook = format!(
            r#"<workbook xmlns="{ns}" xmlns:r="{r}"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#
        );
        let book_rels = format!(
            r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{r}/worksheet" Target="worksheets/sheet1.xml"/>{}</Relationships>"#,
            self.rels
        );
        let root = format!(
            r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{r}/officeDocument" Target="{folder}workbook.xml"/></Relationships>"#
        );
        let overrides: String = (self.parts.iter())
            .map(|(name, _)| {
                format!(r#"<Override PartName="/{folder}{name}" ContentType="{MEDIA}"/>"#)
            })
            .collect();
        let types = format!(
            r#"<Types xmlns="{TYPES}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/{folder}workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/{folder}worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>{overrides}</Types>"#
        );
        let mut entries = vec![
            ("[Content_Types].xml".to_owned(), types),
            ("_rels/.rels".to_owned(), root),
            (format!("{folder}workbook.xml"), workbook),
            (format!("{folder}_rels/workbook.xml.rels"), book_rels),
            (
                format!("{folder}worksheets/sheet1.xml"),
                format!(r#"<worksheet xmlns="{ns}"/>"#),
            ),
        ];
        entries.extend(
            (self.parts.iter()).map(|(name, text)| (format!("{folder}{name}"), text.clone())),
        );
        let pairs: Vec<(&[u8], &[u8])> = (entries.iter())
            .map(|(name, text)| (name.as_bytes(), text.as_bytes()))
            .collect();
        crate::tests::stored(&pairs)
    }
}

/// The bytes of the workbook `name` of `fixtures/`.
pub(super) fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    std::fs::read(path.join(name)).unwrap()
}

/// The text of the part `name` (an entry name) of the zip `bytes`.
pub(super) fn entry(bytes: &[u8], name: &str) -> Option<String> {
    let mut archive = open(bytes.to_vec());
    let index = archive.position(name.as_bytes())?;
    Some(String::from_utf8(read(&mut archive, index)).unwrap())
}

/// The metadata part of `fixtures/dynamic-array.xlsx`, which Excel wrote.
pub(super) fn excel_part() -> String {
    entry(&fixture("dynamic-array.xlsx"), "xl/metadata.xml").unwrap()
}

/// The compressed bytes of the entry `name` of the zip `bytes`.
pub(super) fn raw(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut diagnostics = Diagnostics::new();
    let archive = ZipArchive::open(
        Cursor::new(bytes.to_vec()),
        &ZipLimits::default(),
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    let entry = &archive.entries()[archive.position(name.as_bytes()).unwrap()];
    let range = entry.data_range();
    bytes[range.start as usize..range.end as usize].to_vec()
}

/// The package of the zip `bytes`.
fn package(bytes: Vec<u8>) -> Package<Cursor<Vec<u8>>> {
    let mut diagnostics = Diagnostics::new();
    let package = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics);
    package.unwrap().unwrap()
}

/// What `dynamic_array` gave on a workbook and what the package written
/// holds.
pub(super) struct Run {
    pub(super) number: Option<NonZeroU32>,
    pub(super) bytes: Vec<u8>,
    pub(super) diagnostics: usize,
}

impl Run {
    /// The text of the entry `name` of the package written.
    pub(super) fn part(&self, name: &str) -> Option<String> {
        entry(&self.bytes, name)
    }

    /// Whether the package written holds `text` as it is (a stored entry
    /// that was copied does, one written again is deflated).
    pub(super) fn holds(&self, text: &str) -> bool {
        let needle = text.as_bytes();
        (self.bytes.windows(needle.len())).any(|window| window == needle)
    }
}

/// Calls `dynamic_array` on `package` under `limits` and writes the package.
pub(super) fn try_run_with(
    package: Package<Cursor<Vec<u8>>>,
    limits: &WriteLimits,
) -> Result<Run, WriteError> {
    let mut diagnostics = Diagnostics::new();
    let mut edit = PackageEdit::new(package);
    let number = dynamic_array(&mut edit, limits, &mut diagnostics)?;
    let written = edit.finish(Vec::new(), &mut MemorySpools, limits, &mut diagnostics)?;
    Ok(Run {
        number,
        bytes: written.unwrap_or_default(),
        diagnostics: diagnostics.records().len(),
    })
}

/// [`try_run_with`] on the zip `bytes`, under the default limits.
pub(super) fn try_run(bytes: Vec<u8>) -> Result<Run, WriteError> {
    try_run_with(package(bytes), &WriteLimits::default())
}

/// [`try_run`] that must succeed with no diagnostic.
pub(super) fn run(bytes: Vec<u8>) -> Run {
    let run = try_run(bytes).unwrap();
    assert_eq!(run.diagnostics, 0);
    run
}

/// The number `dynamic_array` gave and the text of `/xl/metadata.xml` after
/// it, for a workbook whose metadata part holds `text`.
pub(super) fn given(text: &str) -> (u32, String, bool) {
    let run = run(Book::with(text).zip());
    let part = run.part("xl/metadata.xml").unwrap();
    (run.number.unwrap().get(), part, run.holds(text))
}

/// The `metadataType` of XLDAPR as Excel writes it and `dynamic_array` adds
/// it, with the prefix `p` (`""` or `"x:"`).
pub(super) fn new_type(p: &str) -> String {
    format!(
        r#"<{p}metadataType name="XLDAPR" minSupportedVersion="120000" copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" clearFormats="1" clearComments="1" assign="1" coerce="1" cellMeta="1"/>"#
    )
}

/// The `bk` of a `futureMetadata` of XLDAPR that `dynamic_array` adds.
pub(super) fn new_bk(p: &str) -> String {
    format!(
        r#"<{p}bk><{p}extLst><{p}ext uri="{{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}}"><xda:dynamicArrayProperties xmlns:xda="{XDA}" fDynamic="1" fCollapsed="0"/></{p}ext></{p}extLst></{p}bk>"#
    )
}

/// The `metadataTypes` element that `dynamic_array` adds.
pub(super) fn new_types(p: &str) -> String {
    format!(
        r#"<{p}metadataTypes count="1">{}</{p}metadataTypes>"#,
        new_type(p)
    )
}

/// The `futureMetadata` element that `dynamic_array` adds.
pub(super) fn new_future(p: &str) -> String {
    format!(
        r#"<{p}futureMetadata name="XLDAPR" count="1">{}</{p}futureMetadata>"#,
        new_bk(p)
    )
}

/// The `bk` of a `cellMetadata` that `dynamic_array` adds, for the type `t`
/// and the future metadata `v`.
pub(super) fn new_cell_bk(p: &str, t: u32, v: u32) -> String {
    format!(r#"<{p}bk><{p}rc t="{t}" v="{v}"/></{p}bk>"#)
}

/// The `cellMetadata` element that `dynamic_array` adds.
pub(super) fn new_cell(p: &str, t: u32, v: u32) -> String {
    format!(
        r#"<{p}cellMetadata count="1">{}</{p}cellMetadata>"#,
        new_cell_bk(p, t, v)
    )
}
