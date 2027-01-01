//! A property of `add_hyperlink` and `remove_hyperlinks` on a worksheet and
//! relationships of any shape: `hyperlinks` repeated, out of order, wrapped in
//! `mc:AlternateContent`, with an attribute twice or a `ref` that is no range, a
//! root with a prefix, a relationship used twice, of another type, or missing,
//! and XML that is cut. Nothing panics, and the package written has what it had
//! byte for byte, but for the links removed and the one added, to cells or to a
//! URL with its relationship, or there is no package.

use super::wrapped::MC;
use super::{NS, Output, R, SHEET, part, r, zip};
use crate::sheet::{Hyperlink, SheetEdit};
use crate::tests::Sink;
use crate::{LinkSource, PackageEdit, WriteError, WriteLimits};
use proptest::prelude::*;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, Target};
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

/// A child of the root; `{p}` is the prefix of the root.
#[derive(Debug, Clone)]
enum Child {
    /// A `hyperlinks` with the attributes of its start tag and what it holds.
    Links(&'static str, Vec<&'static str>),
    /// One with no end tag.
    Empty,
    /// A `hyperlinks` in a wrapper, or with one inside: refused.
    Wrapped(String),
    Margins,
}

const MARGINS: &str = "<{p}pageMargins/>";

impl Child {
    fn text(&self) -> String {
        match self {
            Self::Links(attributes, held) => links(attributes, &held.concat()),
            Self::Empty => "<{p}hyperlinks/>".to_owned(),
            Self::Wrapped(text) => text.clone(),
            Self::Margins => MARGINS.to_owned(),
        }
    }
}

/// A `hyperlinks` that holds `held`.
fn links(attributes: &str, held: &str) -> String {
    format!("<{{p}}hyperlinks{attributes}>{held}</{{p}}hyperlinks>")
}

fn wrapped(inside: &str) -> String {
    format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{inside}</mc:Choice><mc:Fallback/></mc:AlternateContent>"#
    )
}

fn child() -> impl Strategy<Value = Child> {
    let held = || proptest::collection::vec(proptest::sample::select(LINKS), 0..=4);
    prop_oneof![
        8 => held().prop_map(|held| Child::Links("", held)),
        1 => Just(Child::Empty),
        1 => held().prop_map(|held| Child::Links(r#" xmlns:r="urn:r""#, held)),
        1 => held().prop_map(|held| Child::Wrapped(wrapped(&links("", &held.concat())))),
        1 => held().prop_map(|held| Child::Wrapped(links("", &wrapped(&held.concat())))),
        2 => Just(Child::Margins),
    ]
}

/// A share (of 1,000) of a text to cut it at, most often all of it.
fn share() -> impl Strategy<Value = usize> {
    prop_oneof![9 => Just(1_000_usize), 1 => 0..1_000_usize]
}

fn cut(text: &str, share: usize) -> String {
    text[..text.len() * share / 1_000].to_owned()
}

/// The worksheet of `body`, whose elements have a prefix when `prefixed`.
fn worksheet(body: &str, prefixed: bool) -> String {
    let (p, xmlns) = if prefixed { ("x:", ":x") } else { ("", "") };
    let body = body.replace("{p}", p);
    format!(
        r#"<{p}worksheet xmlns{xmlns}="{NS}" xmlns:r="{R}"><{p}sheetData/>{body}</{p}worksheet>"#
    )
}

/// What the children are once the links of `A1` are replaced by one with the
/// attributes `to`, and by `rebound` where `r` is of another namespace.
fn expected(children: &[Child], (to, rebound): (&str, &str)) -> String {
    let new = |to| format!(r#"<{{p}}hyperlink ref="A1" {to}/>"#);
    let on_a1 = |link: &str| {
        link.starts_with("<{p}hyperlink ref=\"A1\"") || link.contains(r#"ref="A1:A1""#)
    };
    let had = (children.iter()).any(|child| !matches!(child, Child::Margins));
    let mut text = String::new();
    if !had {
        text += &links("", &new(to));
    }
    for child in children {
        text += &match child {
            Child::Links(attributes, held) => {
                let kept: String = held.iter().copied().filter(|link| !on_a1(link)).collect();
                let to = if attributes.is_empty() { to } else { rebound };
                links(attributes, &(kept + &new(to)))
            }
            Child::Empty => links("", &new(to)),
            Child::Wrapped(_) => panic!("a wrapper is refused"),
            Child::Margins => MARGINS.to_owned(),
        };
    }
    text
}

/// A Relationships part; an `Id` can be there twice.
fn relationships() -> impl Strategy<Value = String> {
    let held = proptest::collection::vec(proptest::sample::select(RELATIONSHIPS), 0..=5);
    (held, share()).prop_map(|(held, share)| {
        let held = held.concat().replace("{r}", R);
        let text = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{held}</Relationships>"#
        );
        cut(&text, share)
    })
}

/// Where the new link goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    Cells,
    Url,
}

const NEW_URL: &str = "https://example.com/new";

/// The package `bytes` with the links of `A1` replaced, and the `Id` of the
/// relationship of the new one; `None` when the sheet cannot be opened or is
/// refused.
fn replaced(bytes: Vec<u8>, to: To) -> Option<(Vec<u8>, Option<String>)> {
    let mut diagnostics = Diagnostics::new();
    let limits = Limits::default();
    let package = Package::open(Cursor::new(bytes), &limits, &mut diagnostics);
    let mut package = package.unwrap()?;
    let limits = WriteLimits::default();
    let edit = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics);
    let mut edit = edit.unwrap()?;
    let held = package.part(SHEET);
    let known = held.is_some_and(|part| part.relationships_known());
    let ids: Vec<String> = (held.iter())
        .flat_map(|part| part.relationships())
        .map(|held| held.id().to_owned())
        .collect();
    let uses = edit.hyperlink_has_relationship(r("A1"));
    edit.remove_hyperlinks(r("A1"));
    let mut out = PackageEdit::new(package);
    let id = match to {
        To::Cells => None,
        To::Url => {
            let rel_type = Hyperlink::relationship_type(false);
            let source = LinkSource::Part(part(SHEET));
            match out.link_external(source, rel_type, NEW_URL.to_owned()) {
                Ok(id) => Some(id),
                Err(WriteError::RelationshipsUnknown { .. }) if !known => return None,
                Err(error) => panic!("{error}"),
            }
        }
    };
    assert!(id.iter().all(|id| !ids.contains(id)), "{id:?} {ids:?}");
    edit.add_hyperlink(Hyperlink {
        range: r("A1"),
        relationship_id: id.clone(),
        location: Some("New!A1".to_owned()),
        tooltip: None,
    });
    let count = edit.hyperlink_count();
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
    if let Some(id) = &id {
        let held = package.part(SHEET).unwrap().relationships();
        let added: Vec<_> = held.iter().filter(|held| held.id() == id).collect();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].target(), &Target::External(NEW_URL.to_owned()));
    }
    Some((bytes, id))
}

/// Asserts that the other parts of `after` are those of `before`, that the
/// relationships that are not of a link to the outside are there as before, and
/// that the sheet is `sheet`.
fn assert_only_the_links_changed(before: Vec<u8>, after: Vec<u8>, sheet: &str) {
    let (before, after) = (Output { bytes: before }, Output { bytes: after });
    for name in ["/xl/workbook.xml", "/xl/_rels/workbook.xml.rels"] {
        assert_eq!(after.part(name), before.part(name));
    }
    let count = |output: &Output, held: &str| {
        let text = output.part(&format!("/{RELS}"));
        text.matches(&held.replace("{r}", R)).count()
    };
    for held in &RELATIONSHIPS[2..4] {
        assert_eq!(count(&after, held), count(&before, held));
    }
    assert_eq!(after.sheet(), sheet);
}

proptest! {
    #[test]
    fn a_sheet_of_any_shape_is_written_with_the_link_alone_changed_or_refused(
        children in proptest::collection::vec(child(), 0..3),
        prefixed in any::<bool>(),
        share in share(),
        rels in relationships(),
        to in prop_oneof![Just(To::Cells), Just(To::Url)],
    ) {
        let body: String = children.iter().map(Child::text).collect();
        let xml = cut(&worksheet(&body, prefixed), share);
        let bytes = zip(&[&xml], &[(RELS, "", &rels)]);
        if let Some((first, id)) = replaced(bytes.clone(), to) {
            let location = r#"location="New!A1""#;
            let to = id.as_ref().map_or(
                (location.to_owned(), location.to_owned()),
                |id| {
                    let to = format!(r#"r:id="{id}" {location}"#);
                    (to.clone(), format!(r#"xmlns:r="{R}" {to}"#))
                },
            );
            let sheet = worksheet(&expected(&children, (&to.0, &to.1)), prefixed);
            assert_only_the_links_changed(bytes, first.clone(), &sheet);
            // A link to cells is replaced again into the same.
            if id.is_none() {
                let second = replaced(first.clone(), To::Cells).map(|(bytes, _)| bytes);
                prop_assert!(second.as_ref() == Some(&first), "{xml} {rels}");
            }
        }
    }
}
