//! Table parts made at random, some of them broken, written with each change:
//! the part is refused, or what is written is read again with the range given
//! and the columns in the order given. A part that is `resizable` for
//! `ExistingTable` is never refused.

use super::{TableChange, TableEdit};
use crate::sheet::CellRange;
use crate::table::ExistingTable;
use crate::{PartRewriter, WriteError, WriteLimits};
use proptest::prelude::*;

const MAIN: [&str; 2] = [
    "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "http://purl.oclc.org/ooxml/spreadsheetml/main",
];

/// The children of the root in the order of the schema. `P` is where the prefix
/// of the root goes.
const CHILDREN: &[&str] = &[
    r#"<PautoFilter ref="A1:C3"/>"#,
    r#"<PautoFilter ref="x" ref2="&lt;"><PfilterColumn colId="0"/><PsortState ref="A2:C3"/></PautoFilter>"#,
    r#"<PsortState ref="A2:C3"><PsortCondition ref="A2:A3"/></PsortState>"#,
    r#"<PtableColumns count="7"><PtableColumn id="4294967295" name="a"/><PtableColumn id="4294967295" name="b"/></PtableColumns>"#,
    r#"<PtableColumns><!-- c --><PtableColumn id="2" name="c"><PextLst><PtableColumn/></PextLst></PtableColumn> <o:x xmlns:o="urn:o"><PtableColumn/></o:x><PtableColumn name="d_x000A_"/><PtableColumn name="d"/></PtableColumns>"#,
    "<PtableColumns/>",
    r#"<PtableStyleInfo name="S"/>"#,
    r#"<PextLst><PautoFilter ref="A1"/></PextLst>"#,
    r#"<o:tableColumns xmlns:o="urn:o"><PtableColumn name="no"/></o:tableColumns>"#,
    "\n  <!-- <autoFilter/> -->",
];

/// Children that are not of the form of the schema, or that break the XML.
const BROKEN: &[&str] = &[
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><PautoFilter ref="A1:C3"/></mc:Choice></mc:AlternateContent>"#,
    ),
    concat!(
        r#"<PtableColumns><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Fallback><PtableColumn name="a"/></mc:Fallback></mc:AlternateContent></PtableColumns>"#,
    ),
    r#"<PtableColumns><PtableColumn id="1"/></PtableColumns>"#,
    r#"<PautoFilter ref="A1:C3" ref="A1:C3"/>"#,
    "<PtableColumns>",
    "</PtableColumns>",
    "<PautoFilter ref=A1/>",
    "<q:autoFilter/>",
    "<Pother/>",
    "&undefined;",
];

/// Children in any order, or in that of the schema, at most one of `BROKEN`.
fn children() -> impl Strategy<Value = Vec<&'static str>> {
    let picked = proptest::collection::vec(0..CHILDREN.len(), 0..7);
    let broken = (
        proptest::sample::select(BROKEN),
        any::<prop::sample::Index>(),
    );
    let broken = proptest::option::weighted(0.25, broken);
    (picked, any::<bool>(), broken).prop_map(|(mut picked, sorted, broken)| {
        if sorted {
            picked.sort_unstable();
            picked.dedup();
        }
        let mut children: Vec<&str> = picked.into_iter().map(|at| CHILDREN[at]).collect();
        if let Some((text, at)) = broken {
            children.insert(at.index(children.len() + 1), text);
        }
        children
    })
}

/// The table of the part `xml`; `None` for one that is not read.
fn read(xml: &str) -> Option<ExistingTable> {
    let read = ExistingTable::read(xml.as_bytes(), &WriteLimits::default().xml);
    read.ok().flatten()
}

/// The names of the columns of the part `xml`, when its table is read and
/// `resizable`.
fn names_of(xml: &str) -> Option<Vec<String>> {
    read(xml).filter(|table| table.resizable)?;
    let names = ExistingTable::column_names(xml.as_bytes(), &WriteLimits::default().xml);
    Some(names.unwrap())
}

fn rewrite(change: TableChange, xml: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut edit = TableEdit::new(change, WriteLimits::default());
    match edit.rewrite(&mut xml.as_bytes(), &mut out) {
        Ok(()) => Some(String::from_utf8(out).unwrap()),
        Err(error) => {
            assert!(matches!(error, WriteError::Invalid(_)), "{error}");
            None
        }
    }
}

proptest! {
    #[test]
    fn a_table_part_is_refused_or_written_with_the_change(
        children in children(),
        attributes in proptest::sample::select(&[
            "", r#" insertRow="1""#, r#" totalsRowCount="1""#, r#" headerRowCount="0""#, r#" ref="A1""#,
        ][..]),
        prefixed in any::<bool>(),
        strict in any::<bool>(),
        turn in any::<prop::sample::Index>(),
        cut in proptest::option::weighted(0.1, 1..500_usize),
    ) {
        let (prefix, xmlns) = if prefixed { ("x:", "xmlns:x") } else { ("", "xmlns") };
        let main = MAIN[usize::from(strict)];
        let body = children.concat();
        let body = body.replace("<P", &format!("<{prefix}")).replace("</P", &format!("</{prefix}"));
        let mut xml = format!(r#"<{prefix}table {xmlns}="{main}" ref="A1:C3"{attributes}>{body}</{prefix}table>"#);
        let cut = cut.filter(|&at| at < xml.len());
        xml.truncate(cut.unwrap_or(xml.len()));
        let before = read(&xml);
        let names = names_of(&xml);
        let range = CellRange::parse("A1:C9").unwrap();

        // The first column goes to any place.
        let mut order: Vec<usize> = (0..names.as_ref().map_or(1, Vec::len)).collect();
        if !order.is_empty() {
            let len = order.len();
            order.rotate_left(turn.index(len));
        }
        let moved = names.as_ref().map(|names| {
            order.iter().map(|&at| names[at].clone()).collect::<Vec<_>>()
        });
        for (change, columns) in [
            (TableChange::Range(range), names.clone()),
            (TableChange::Rows { range, columns: order.clone() }, moved),
        ] {
            let written = rewrite(change, &xml);
            prop_assert!(names.is_none() || written.is_some(), "refused: {}", xml);
            if let Some(got) = written {
                prop_assert_eq!(cut, None);
                let after = read(&got).unwrap();
                prop_assert_eq!(after.range, range);
                prop_assert!(!after.insert_row);
                if names.is_some() {
                    prop_assert_eq!(names_of(&got), columns);
                }
            }
        }
        let written = rewrite(TableChange::InsertRow, &xml);
        prop_assert_eq!(written.is_some(), before.is_some());
        if let Some((got, before)) = written.zip(before) {
            let expected = ExistingTable { insert_row: false, ..before };
            prop_assert_eq!(read(&got), Some(expected));
        }
    }
}
