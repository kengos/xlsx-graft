//! A property of the changes to a table part of any shape: its elements
//! repeated, out of order, in `mc:AlternateContent` or with one inside, with a
//! wrong `count`, an attribute twice, an `id` at the limits, more or fewer
//! columns than its `ref`, a root with a prefix, and XML that is cut. Nothing
//! panics: a part that is read takes the changes it says it takes, and is then
//! read as the table of the change.

use super::{MC, NS, STRICT};
use crate::PartRewriter;
use crate::sheet::CellRange;
use crate::table::edit::rewriter::TableRewriter;
use crate::table::existing::scan;
use crate::table::{ExistingTable, TableChange};
use proptest::prelude::*;
use xlsx_graft_package::PartName;
use xlsx_graft_xml::XmlLimits;

/// The children a table is made of; `{p}` is the prefix of the root.
const CHILDREN: &[&str] = &[
    r#"<{p}autoFilter ref="A1:C5"/>"#,
    r#"<{p}autoFilter ref="x"><{p}filterColumn colId="0" hiddenButton="1"/><{p}filterColumn colId="4294967296" showButton="0"/></{p}autoFilter>"#,
    r#"<{p}autoFilter><{p}filterColumn colId="2" showButton="0"><mc:AlternateContent><mc:Choice Requires="x14"><{p}iconFilter/></mc:Choice></mc:AlternateContent></{p}filterColumn><{p}sortState/></{p}autoFilter>"#,
    r#"<{p}autoFilter ref="A1:C5"><mc:AlternateContent><mc:Choice Requires="x"><{p}filterColumn colId="1"/></mc:Choice></mc:AlternateContent></{p}autoFilter>"#,
    r#"<{p}sortState ref="A2:C5"><{p}sortCondition ref="A2:A5"/></{p}sortState>"#,
    "<{p}sortState/>",
    r#"<{p}tableColumns count="0"/>"#,
    r#"<{p}tableColumns count="4294967296"><{p}tableColumn id="1" id="2" name="a"/></{p}tableColumns>"#,
    r#"<{p}tableStyleInfo name="s"/>"#,
    "<{p}extLst><{p}tableColumns/><{p}autoFilter/></{p}extLst>",
    "<!-- <autoFilter/> --> ",
    r#"<q:autoFilter xmlns:q="urn:q"/>"#,
];

/// What a `tableColumns` holds.
const COLUMNS: &[&str] = &[
    r#"<{p}tableColumn id="1" name="a"/>"#,
    r#"<{p}tableColumn id="4294967295" name="b_x000a_"><{p}calculatedColumnFormula>1</{p}calculatedColumnFormula></{p}tableColumn>"#,
    r#"<{p}tableColumn id="4294967296" name="c"><mc:AlternateContent><mc:Choice Requires="x"/></mc:AlternateContent></{p}tableColumn>"#,
    r#"<{p}tableColumn id="0" name="d"></{p}tableColumn><!--c-->"#,
];

const ODD_COLUMNS: &[&str] = &[
    r#"<{p}tableColumn id="3"/>"#,
    r#"<mc:AlternateContent><mc:Choice Requires="x"><{p}tableColumn id="1" name="a"/></mc:Choice></mc:AlternateContent>"#,
    r#"<q:tableColumn xmlns:q="urn:q" name="z"/>"#,
];

fn list() -> impl Strategy<Value = String> {
    let column = prop_oneof![
        12 => proptest::sample::select(COLUMNS),
        1 => proptest::sample::select(ODD_COLUMNS),
    ];
    let columns = proptest::collection::vec(column, 2..5);
    columns.prop_map(|columns| {
        format!(
            r#"<{{p}}tableColumns count="7">{}</{{p}}tableColumns>"#,
            columns.concat()
        )
    })
}

fn child() -> impl Strategy<Value = String> {
    let plain = || proptest::sample::select(CHILDREN).prop_map(str::to_owned);
    let wrapped = prop_oneof![plain(), list()].prop_map(|child| {
        format!(r#"<mc:AlternateContent><mc:Choice Requires="x"/><mc:Fallback>{child}</mc:Fallback></mc:AlternateContent>"#)
    });
    prop_oneof![8 => plain(), 1 => wrapped, 1 => list()]
}

/// A table part, whole or cut at a share (of 1,000) of its length.
fn table() -> impl Strategy<Value = String> {
    let cut = prop_oneof![6 => Just(1_000_usize), 1 => 0..1_000_usize];
    let children = || proptest::collection::vec(child(), 0..3);
    let root = (any::<bool>(), any::<bool>(), 1..5_u8);
    (children(), list(), children(), root, cut).prop_map(
        |(before, columns, after, (prefixed, strict, width), cut)| {
            let (p, xmlns) = if prefixed { ("x:", ":x") } else { ("", "") };
            let namespace = if strict { STRICT } else { NS };
            let last = char::from(b'@' + width);
            let body = format!("{}{columns}{}", before.concat(), after.concat()).replace("{p}", p);
            let xml = format!(
                r#"<{p}table xmlns{xmlns}="{namespace}" {MC} id="1" ref="A1:{last}5" insertRow="1">{body}</{p}table>"#
            );
            xml[..xml.len() * cut / 1_000].to_owned()
        },
    )
}

fn read(xml: &str) -> Option<ExistingTable> {
    let part = PartName::parse("/xl/tables/table1.xml").unwrap();
    let read = ExistingTable::read(&part, xml.as_bytes(), &XmlLimits::default());
    read.ok().flatten()
}

/// The names of the columns of the table `xml`, which can be read.
fn names(xml: &str) -> Vec<String> {
    let part = PartName::parse("/xl/tables/table1.xml").unwrap();
    let mut names = Vec::new();
    let named = |name: &str| names.push(name.to_owned());
    scan(&part, xml.as_bytes(), &XmlLimits::default(), named).unwrap();
    names
}

fn rewritten(xml: &str, change: TableChange) -> String {
    let mut out = Vec::new();
    let mut rewriter = TableRewriter::new(change, XmlLimits::default());
    rewriter.rewrite(&mut xml.as_bytes(), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The `tableColumn` elements of `xml` that `COLUMNS` holds, in their order.
fn elements(xml: &str) -> Vec<usize> {
    let ids = [
        r#"id="1" name="a""#,
        r#"id="4294967295""#,
        r#"id="4294967296" name="c""#,
        r#"id="0""#,
    ];
    let mut found: Vec<(usize, usize)> = (ids.iter().enumerate())
        .flat_map(|(kind, id)| xml.match_indices(id).map(move |(at, _)| (at, kind)))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, kind)| kind).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_024))]

    #[test]
    fn a_part_of_any_shape_takes_the_changes_it_says_it_takes(
        xml in table(),
        rows in 2..9_u32,
        seed in any::<[u8; 4]>(),
    ) {
        let Some(before) = read(&xml) else {
            return Ok(());
        };
        prop_assert!(before.insert_row);
        let last = before.range.last().column();
        let end = xlsx_graft_cell::CellRef::new(last, rows).unwrap();
        let range = CellRange::new(before.range.first(), end);

        // The changes a caller may make of any table.
        let filled = rewritten(&xml, TableChange::FillInsertRow);
        prop_assert_eq!(&filled, &xml.replacen(r#" insertRow="1""#, "", 1));
        if before.extendable {
            let extended = rewritten(&xml, TableChange::Extend { range });
            let expected = ExistingTable { range, insert_row: false, ..before.clone() };
            prop_assert_eq!(read(&extended), Some(expected), "{}", extended);
        }
        if !before.reorderable {
            return Ok(());
        }
        let old_names = names(&xml);
        let mut order: Vec<usize> = (0..old_names.len()).collect();
        order.sort_by_key(|position| (seed[*position], *position));
        let change = TableChange::Replace { range, order: order.clone() };
        let replaced = rewritten(&xml, change);
        let expected = ExistingTable { range, insert_row: false, ..before };
        prop_assert_eq!(read(&replaced), Some(expected), "{}", replaced);
        let moved: Vec<String> = order.iter().map(|&position| old_names[position].clone()).collect();
        prop_assert_eq!(names(&replaced), moved, "{}", replaced);
        let (old, new) = (elements(&xml), elements(&replaced));
        let moved: Vec<usize> = order.iter().map(|&position| old[position]).collect();
        prop_assert_eq!(new, moved, "{}", replaced);
        prop_assert!(!replaced.contains("sortState"), "{}", replaced);
        // The conditions are gone, and the buttons are inside the columns.
        prop_assert!(!replaced.contains("iconFilter"), "{}", replaced);
        prop_assert!(!replaced.contains(r#"colId="4294967296""#), "{}", replaced);
    }
}
