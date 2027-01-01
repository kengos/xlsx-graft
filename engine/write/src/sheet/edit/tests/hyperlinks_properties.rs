//! A property of `add_hyperlink` and `remove_hyperlinks` on a worksheet and
//! relationships of any shape: `hyperlinks` repeated, out of order, wrapped in
//! `mc:AlternateContent`, with an attribute twice or a `ref` that is no range, a
//! root with a prefix, a relationship used twice, of another type, or missing,
//! and XML that is cut. Nothing panics, and the package written is read again
//! with the link, or there is no package.

use super::wrapped::MC;
use super::{NS, R, SHEET, part, r, zip};
use crate::sheet::{Hyperlink, SheetEdit};
use crate::tests::Sink;
use crate::{PackageEdit, WriteError, WriteLimits};
use proptest::prelude::*;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_spool::MemorySpools;

const RELS: &str = "xl/worksheets/_rels/sheet1.xml.rels";

/// The children a `hyperlinks` is made of; `{p}` is the prefix of the root.
const LINKS: &[&str] = &[
    r#"<{p}hyperlink ref="A1" r:id="rId1"/>"#,
    r#"<{p}hyperlink ref="A1:A1" r:id="rId2"></{p}hyperlink>"#,
    r#"<{p}hyperlink ref="A1" r:id="rId1" location="a" tooltip="b"><{p}extLst/></{p}hyperlink>"#,
    r#"<{p}hyperlink ref="B2:C3" r:id="rId1"/>"#,
    r#"<{p}hyperlink ref="C4" r:id="rId3"/>"#,
    r#"<{p}hyperlink ref="A1" ref="B1" r:id="rId3" r:id="rId4"/>"#,
    r#"<{p}hyperlink ref="A0" r:id="rId9"/>"#,
    r#"<{p}hyperlink ref="" location="Sheet1!A1"/>"#,
    "<{p}hyperlink/>",
    r#"<q:hyperlink xmlns:q="urn:q" ref="A1"/>"#,
    "<!--c-->",
];

/// The relationships of the sheet.
const RELATIONSHIPS: &[&str] = &[
    r#"<Relationship Id="rId1" Type="{r}/hyperlink" Target="https://example.com/1" TargetMode="External"/>"#,
    r#"<Relationship Id="rId2" Type="{r}/hyperlink" Target="https://example.com/2" TargetMode="External"/>"#,
    r#"<Relationship Id="rId3" Type="{r}/hyperlink" Target="/xl/workbook.xml"/>"#,
    r#"<Relationship Id="rId4" Type="{r}/oleObject" Target="file:///a" TargetMode="External"/>"#,
    r#"<Relationship Id="rId5" Type="{r}/hyperlink" Target="/xl/nothing.xml"/>"#,
    r#"<Relationship Id="rId6"/>"#,
];

fn any_of(values: &'static [&'static str], most: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(values), 0..=most)
        .prop_map(|values| values.concat())
}

/// A child of the root: a `hyperlinks`, or one in a wrapper, or around one.
fn child() -> impl Strategy<Value = String> {
    let wrapped = |inside: String| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{inside}</mc:Choice><mc:Fallback/></mc:AlternateContent>"#
        )
    };
    let links = || any_of(LINKS, 4);
    prop_oneof![
        8 => links().prop_map(|links| format!("<{{p}}hyperlinks>{links}</{{p}}hyperlinks>")),
        1 => Just("<{p}hyperlinks/>".to_owned()),
        1 => links().prop_map(|links| format!(r#"<{{p}}hyperlinks xmlns:r="urn:r">{links}</{{p}}hyperlinks>"#)),
        1 => links().prop_map(move |links| wrapped(format!("<{{p}}hyperlinks>{links}</{{p}}hyperlinks>"))),
        1 => links().prop_map(move |links| format!("<{{p}}hyperlinks>{}</{{p}}hyperlinks>", wrapped(links))),
        2 => Just("<{p}pageMargins/>".to_owned()),
    ]
}

/// The text cut at a share (of 1,000) of its length, most often not.
fn cut(text: impl Strategy<Value = String>) -> impl Strategy<Value = String> {
    let share = prop_oneof![9 => Just(1_000_usize), 1 => 0..1_000_usize];
    (text, share).prop_map(|(text, share)| text[..text.len() * share / 1_000].to_owned())
}

fn worksheet() -> impl Strategy<Value = String> {
    let body = proptest::collection::vec(child(), 0..3);
    cut((body, any::<bool>()).prop_map(|(children, prefixed)| {
        let (p, xmlns) = if prefixed { ("x:", ":x") } else { ("", "") };
        let body = children.concat().replace("{p}", p);
        format!(
            r#"<{p}worksheet xmlns{xmlns}="{NS}" xmlns:r="{R}"><{p}sheetData/>{body}</{p}worksheet>"#
        )
    }))
}

/// A Relationships part; an `Id` can be there twice.
fn relationships() -> impl Strategy<Value = String> {
    cut(any_of(RELATIONSHIPS, 5).prop_map(|held| {
        let held = held.replace("{r}", R);
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{held}</Relationships>"#
        )
    }))
}

/// The package `bytes` with the links of `A1` replaced, `None` when the sheet
/// cannot be opened or is refused.
fn replaced(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let mut diagnostics = Diagnostics::new();
    let limits = Limits::default();
    let package = Package::open(Cursor::new(bytes), &limits, &mut diagnostics);
    let mut package = package.unwrap()?;
    let limits = WriteLimits::default();
    let edit = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics);
    let mut edit = edit.unwrap()?;
    let known = (package.part(SHEET)).is_some_and(|part| part.relationships_known());
    let uses = edit.hyperlink_has_relationship(r("A1"));
    edit.remove_hyperlinks(r("A1"));
    edit.add_hyperlink(Hyperlink {
        range: r("A1"),
        relationship_id: None,
        location: Some("New!A1".to_owned()),
        tooltip: None,
    });
    let count = edit.hyperlink_count();
    let mut out = PackageEdit::new(package);
    match edit.apply(&mut out) {
        Ok(()) => {}
        Err(WriteError::RelationshipsUnknown { .. }) if uses && !known => return None,
        Err(error) => panic!("{error}"),
    }
    let before = diagnostics.records().len();
    let sink = out.finish(
        Sink::default(),
        &mut MemorySpools,
        &limits,
        &mut diagnostics,
    );
    let sink = sink.unwrap();
    assert_eq!(sink.is_none(), diagnostics.records().len() > before);
    let bytes = sink?.bytes;
    // The package written has the link, and is as its edit counted.
    let mut again = Diagnostics::new();
    let package = Package::open(Cursor::new(bytes.clone()), &Limits::default(), &mut again);
    let mut package = package.unwrap().unwrap();
    let edit = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut again);
    let edit = edit.unwrap().unwrap();
    assert_eq!(edit.hyperlink_count(), count);
    let same = edit.hyperlink_ranges().filter(|&range| range == r("A1"));
    assert_eq!(same.count(), 1);
    Some(bytes)
}

proptest! {
    #[test]
    fn a_sheet_of_any_shape_is_written_with_the_link_or_refused(
        xml in worksheet(),
        rels in relationships(),
    ) {
        let bytes = zip(&[&xml], &[(RELS, "", &rels)]);
        if let Some(first) = replaced(bytes) {
            // What is written is replaced again into the same.
            let second = replaced(first.clone());
            prop_assert!(second.as_ref() == Some(&first), "{xml} {rels}");
        }
    }
}
