//! `SharedTables`: which parts it holds for a package of worksheets and
//! tables, of the relationships each worksheet has.

use super::SharedTables;
use crate::tests::stored;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};

const TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table";
const STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/table";
const DRAWING: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing";

/// The numbers of the parts `/xl/tables/table1.xml` to `table4.xml` that are
/// shared in a package whose worksheets have the relationships `sheets`, each
/// the type and the `Target`.
fn shared(sheets: &[&[(&str, &str)]]) -> Vec<usize> {
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let mut entries = vec![("[Content_Types].xml".to_owned(), types.to_owned())];
    for (sheet, links) in sheets.iter().enumerate() {
        let links: String = (links.iter().enumerate())
            .map(|(id, (kind, target))| {
                format!(r#"<Relationship Id="rId{id}" Type="{kind}" Target="{target}"/>"#)
            })
            .collect();
        let part = format!("xl/worksheets/sheet{sheet}.xml");
        let rels = format!("xl/worksheets/_rels/sheet{sheet}.xml.rels");
        entries.push((part, "<worksheet/>".to_owned()));
        entries.push((
            rels,
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{links}</Relationships>"#
            ),
        ));
    }
    let table = |number: usize| {
        (
            format!("xl/tables/table{number}.xml"),
            "<table/>".to_owned(),
        )
    };
    entries.extend((1..=4).map(table));
    let entries: Vec<(&[u8], &[u8])> = (entries.iter())
        .map(|(name, text)| (name.as_bytes(), text.as_bytes()))
        .collect();
    let zip = Cursor::new(stored(&entries));
    let package = Package::open(zip, &Limits::default(), &mut Diagnostics::new());
    let shared = SharedTables::of(&package.unwrap().unwrap());
    let has = |name: String| shared.has(&PartName::parse(&name).unwrap());
    (1..=4)
        .inspect(|number| {
            let (as_written, upper) = (
                format!("/xl/tables/table{number}.xml"),
                format!("/XL/Tables/TABLE{number}.xml"),
            );
            assert_eq!(has(as_written), has(upper));
        })
        .filter(|number| has(format!("/xl/tables/table{number}.xml")))
        .collect()
}

#[test]
fn a_part_is_shared_when_two_worksheets_target_it_in_any_spelling() {
    let one = (TRANSITIONAL, "../tables/table1.xml");
    let two = (TRANSITIONAL, "../tables/table2.xml");
    let three = (TRANSITIONAL, "/xl/tables/table3.xml");
    assert_eq!(shared(&[]), [0; 0]);
    assert_eq!(shared(&[&[one, two], &[three]]), [0; 0]);
    assert_eq!(shared(&[&[one, two], &[three], &[two]]), [2]);
    let strict = (STRICT, "../Tables/TABLE1.xml");
    assert_eq!(
        shared(&[&[one, three], &[two, strict], &[strict, three]]),
        [1, 3]
    );
}

#[test]
fn a_part_that_one_worksheet_targets_twice_is_shared_only_with_another() {
    let one = (TRANSITIONAL, "../tables/table1.xml");
    let two = (TRANSITIONAL, "../tables/table2.xml");
    assert_eq!(shared(&[&[one, one], &[two]]), [0; 0]);
    assert_eq!(shared(&[&[one, one], &[two, one]]), [1]);
}

#[test]
fn a_relationship_that_is_not_to_a_table_or_not_to_a_part_shares_nothing() {
    let one = (TRANSITIONAL, "../tables/table1.xml");
    let drawing = (DRAWING, "../tables/table1.xml");
    let none = (TRANSITIONAL, "../tables/table9.xml");
    assert_eq!(shared(&[&[one, none], &[drawing, none]]), [0; 0]);
}
