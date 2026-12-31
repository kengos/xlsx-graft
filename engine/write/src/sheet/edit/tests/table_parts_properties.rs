//! A worksheet made at random, whose root holds `tableParts` and other children
//! in any order, some of them broken, given two tables: it is refused with a
//! diagnostic, or what is written is the part with the two `tablePart`s added
//! once and the `count` right, and is read again. And table parts made at
//! random, whose `id`s are read: a new table never takes one of them.

use super::{NS, R, STRICT_NS, Sink, TABLE, open, package, part, zip};
use crate::sheet::{CellRange, SheetEdit};
use crate::structure::StructureEdit;
use crate::table::NewTable;
use crate::{PackageEdit, WriteLimits};
use proptest::prelude::*;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_spool::MemorySpools;

/// The `tableParts` a part may have. `P` is where the prefix of the root goes.
const LISTS: &[&str] = &[
    r#"<PtableParts count="1"><PtablePart r:id="rId1"/></PtableParts>"#,
    r#"<PtableParts count="7"><PtablePart r:id="rId1"/><!-- c --><PtablePart r:id="rId2"></PtablePart></PtableParts>"#,
    "<PtableParts/>",
    "<PtableParts></PtableParts>",
    r#"<PtableParts count="x" other="&lt;"><PtablePart/><PextLst><PtablePart/></PextLst></PtableParts>"#,
    r#"<PtableParts xmlns:r="urn:o"><PtablePart r:id="rId1"/></PtableParts>"#,
];

/// The other children of the root.
const OTHERS: &[&str] = &[
    r#"<PsheetData><Prow r="1"/></PsheetData>"#,
    "<PpageMargins/>",
    "<PextLst/>",
    r#"<o:tableParts xmlns:o="urn:o"/>"#,
    "<!-- <tableParts/> -->",
    "\n  ",
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><Pcontrols/></mc:Choice></mc:AlternateContent>"#,
    ),
];

/// Children that are refused, or that break the XML.
const BROKEN: &[&str] = &[
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><PtableParts/></mc:Choice></mc:AlternateContent>"#,
    ),
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"/><mc:Fallback><PtableParts/></mc:Fallback></mc:AlternateContent>"#,
    ),
    r#"<PtableParts count="1">"#,
    "</PtableParts>",
    r#"<PtableParts count="1" count="2"/>"#,
    "<PtableParts count=1/>",
    "<PtableParts count=\"1/>",
    "<q:tableParts/>",
    "&undefined;",
];

/// The children of the root: at most one of them is of `BROKEN`, because the
/// open quotes of two would close each other.
fn children() -> impl Strategy<Value = Vec<&'static str>> {
    let child = prop_oneof![
        1 => proptest::sample::select(LISTS),
        2 => proptest::sample::select(OTHERS),
    ];
    let broken = (
        proptest::sample::select(BROKEN),
        any::<prop::sample::Index>(),
    );
    (
        proptest::collection::vec(child, 0..6),
        proptest::option::weighted(0.3, broken),
    )
        .prop_map(|(mut children, broken)| {
            if let Some((text, at)) = broken {
                children.insert(at.index(children.len() + 1), text);
            }
            children
        })
}

/// The sheet `xml` with the tables `new1` and `new2` added, or how many
/// diagnostics it was refused with. An error of the writer fails the test.
fn added(xml: &str) -> Result<String, usize> {
    let mut package = package(zip(&[xml], &[]));
    let (limits, mut diagnostics) = (WriteLimits::default(), Diagnostics::new());
    let name = part(super::SHEET);
    let opened = SheetEdit::open(&mut package, &name, &limits, &mut diagnostics).unwrap();
    let Some(mut sheet) = opened else {
        return Err(diagnostics.records().len());
    };
    sheet.add_table_parts(["new1".to_owned(), "new2".to_owned()]);
    let mut edit = PackageEdit::new(package);
    sheet.apply(&mut edit).unwrap();
    let written = edit.finish(
        Sink::default(),
        &mut MemorySpools,
        &limits,
        &mut diagnostics,
    );
    match written.unwrap() {
        Some(sink) => Ok(super::Output { bytes: sink.bytes }.sheet()),
        None => Err(diagnostics.records().len()),
    }
}

/// The attributes of a `table` element, some of which hold its `id`, with the
/// `id` that is read.
const IDS: &[(&str, Option<u32>)] = &[
    (r#"id="1""#, Some(1)),
    (r#"id=" 2 ""#, Some(2)),
    (r#"id="3" name="A""#, Some(3)),
    (r#"id="4294967295""#, Some(u32::MAX)),
    (r#"id="4294967296""#, None),
    (r#"id="0""#, Some(0)),
    (r#"id="-1""#, None),
    (r#"id="""#, None),
    (r#"x:id="1" xmlns:x="urn:x""#, None),
    ("", None),
];

proptest! {
    #[test]
    fn a_worksheet_is_refused_or_written_with_the_tables_added_once(
        children in children(),
        prefixed in any::<bool>(),
        strict in any::<bool>(),
        cut in proptest::option::weighted(0.1, 1..400_usize),
    ) {
        let (prefix, xmlns) = if prefixed { ("x:", "xmlns:x") } else { ("", "xmlns") };
        let main = if strict { STRICT_NS } else { NS };
        let body: String = children.concat();
        let body = body.replace("<P", &format!("<{prefix}")).replace("</P", &format!("</{prefix}"));
        let mut xml = format!(
            r#"<{prefix}worksheet {xmlns}="{main}" xmlns:r="{R}">{body}</{prefix}worksheet>"#
        );
        let cut = cut.filter(|&at| at < xml.len());
        xml.truncate(cut.unwrap_or(xml.len()));
        match added(&xml) {
            Err(diagnostics) => prop_assert!(diagnostics > 0),
            Ok(got) => {
                prop_assert_eq!(cut, None);
                let lists = children.iter().filter(|text| text.contains("<PtableParts"));
                prop_assert!(lists.count() <= 1);
                prop_assert!(got.contains(r#":id="new1"/>"#));
                prop_assert_eq!(got.matches(r#":id="new"#).count(), 2);
                // What is written is read again, with the tables counted.
                let again = open(&got);
                let count = again.table_parts.count;
                prop_assert!(again.table_parts.wrapped.is_none());
                let counted = format!(r#"count="{count}""#);
                prop_assert!(got.contains(&counted), "{}", got);
                let twice = added(&got).unwrap();
                prop_assert_eq!(open(&twice).table_parts.count, count + 2);
            }
        }
    }

    #[test]
    fn a_new_table_takes_the_least_id_that_no_table_has(
        ids in proptest::collection::vec(proptest::sample::select(IDS), 0..6),
        broken in proptest::option::weighted(0.2, proptest::sample::select(
            &[r#"<table id="1" id="2"/>"#, "<table", "", "<table></x>"][..]
        )),
    ) {
        let mut texts: Vec<String> = (ids.iter())
            .map(|(attributes, _)| format!(r#"<table xmlns="{NS}" {attributes}/>"#))
            .collect();
        texts.extend(broken.map(str::to_owned));
        let names: Vec<String> = (1..=texts.len()).map(|n| format!("xl/tables/table{n}.xml")).collect();
        let extra: Vec<(&str, &str, &str)> = (names.iter().zip(&texts))
            .map(|(name, text)| (name.as_str(), TABLE, text.as_str()))
            .collect();
        let sheet = super::sheet("<sheetData/>");
        let mut diagnostics = Diagnostics::new();
        let bytes = Cursor::new(zip(&[&sheet], &extra));
        let mut package = Package::open(bytes, &Limits::default(), &mut diagnostics).unwrap().unwrap();
        let limits = WriteLimits::default();
        let Some(edit) = StructureEdit::open(&mut package, &limits, &mut diagnostics).unwrap() else {
            prop_assert!(diagnostics.has_errors() && broken.is_some());
            return Ok(());
        };
        let mut parts = edit.table_parts();
        let mut edit = PackageEdit::new(package);
        let table = NewTable {
            name: "T".to_owned(),
            range: CellRange::parse("A1:A2").unwrap(),
            columns: vec!["C".to_owned()],
            style: None,
            filter_buttons: false,
        };
        parts.add(&mut edit, &part(super::SHEET), table).unwrap();
        let written = super::finish(edit).part(&format!("/xl/tables/table{}.xml", texts.len() + 1));
        let taken = |id: u32| ids.iter().any(|(_, found)| *found == Some(id));
        let least = (1..).find(|&id| !taken(id)).unwrap();
        prop_assert!(written.contains(&format!(r#" id="{least}" name="T""#)), "{}", written);
    }
}
