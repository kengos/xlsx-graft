//! `ExistingTable::column_order`: the order a header row gives, at the most
//! columns and the longest names a table has; each header that is not the names
//! once; and a part that cannot be read again.

use crate::WriteError;
use crate::table::tests::package;
use crate::table::{ExistingTable, HeaderOrder};
use std::io::Cursor;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_package::{Package, PartName};
use xlsx_graft_xml::XmlLimits;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;

/// The package whose one table part is `xml`, and the table read from it.
fn opened(xml: &str) -> (Package<Cursor<Vec<u8>>>, ExistingTable) {
    let part = PartName::parse("/xl/tables/table1.xml").unwrap();
    let table = ExistingTable::read(&part, xml.as_bytes(), &XmlLimits::default());
    (package(&[(1, xml)], RELS), table.unwrap().unwrap())
}

/// A table over `range` with the columns `names`, as they are written.
fn xml(range: &str, names: &[&str]) -> String {
    let columns: String = (names.iter())
        .map(|name| format!(r#"<tableColumn id="1" name="{name}"/>"#))
        .collect();
    format!(r#"<table xmlns="{NS}" ref="{range}"><tableColumns>{columns}</tableColumns></table>"#)
}

/// The order of the columns of the table `xml` for the header `header`, which
/// gives no diagnostic.
fn order(xml: &str, header: &[Option<&str>]) -> HeaderOrder {
    let (mut package, table) = opened(xml);
    let header: Vec<Option<String>> = (header.iter())
        .map(|text| text.map(str::to_owned))
        .collect();
    let (limits, mut found) = (XmlLimits::default(), Diagnostics::new());
    let order = table.column_order(&mut package, &header, &limits, &mut found);
    assert!(found.records().is_empty());
    order.unwrap().unwrap()
}

#[test]
fn each_text_of_the_header_has_the_position_of_the_column_of_that_name() {
    let three = xml("B3:D9", &["a", "b_x000a_", "c&lt;"]);
    let of = |header: [&str; 3]| order(&three, &header.map(Some));
    assert_eq!(of(["a", "b\n", "c<"]), HeaderOrder::Order(vec![0, 1, 2]));
    assert_eq!(of(["c<", "a", "b\n"]), HeaderOrder::Order(vec![2, 0, 1]));
    assert_eq!(of(["b\n", "c<", "a"]), HeaderOrder::Order(vec![1, 2, 0]));
}

#[test]
fn a_header_that_is_not_each_name_once_gives_no_order() {
    let three = xml("B3:D9", &["a", "b", "c"]);
    let a = Some("a");
    for header in [
        &[][..],
        &[a, Some("b")],
        &[a, Some("b"), None],
        &[a, Some("b"), a],
        &[a, Some("b"), Some("C")],
        &[a, Some("b"), Some("c ")],
        &[a, Some("b"), Some("")],
        &[a, Some("b"), Some("c"), Some("d")],
    ] {
        assert_eq!(
            order(&three, header),
            HeaderOrder::NotTheNames,
            "{header:?}"
        );
    }
    // A part whose own names are not unique.
    let twice = xml("B3:C9", &["a", "a"]);
    assert_eq!(order(&twice, &[a, a]), HeaderOrder::NotTheNames);
    assert_eq!(order(&twice, &[a, Some("b")]), HeaderOrder::NotTheNames);
    assert_eq!(order(&twice, &[a]), HeaderOrder::NotTheNames);
}

#[test]
fn a_table_whose_columns_cannot_be_put_in_order_has_no_order_for_its_own_names() {
    let header = [Some("a"), Some("b")];
    let list =
        |name: &str| format!(r#"<tableColumns><tableColumn id="1" name="{name}"/></tableColumns>"#);
    let two = format!(
        r#"<table xmlns="{NS}" ref="A1:B2">{}{}</table>"#,
        list("a"),
        list("b")
    );
    for xml in [two, xml("A1:C2", &["a", "b"])] {
        assert!(!opened(&xml).1.reorderable, "{xml}");
        assert_eq!(order(&xml, &header), HeaderOrder::NotTheNames, "{xml}");
    }
}

#[test]
fn the_most_columns_with_the_longest_names_are_put_in_order() {
    let names: Vec<String> = (0..16_384).map(|n| format!("{n:a>255}")).collect();
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    let whole = xml("A1:XFD2", &names);
    let reversed: Vec<Option<&str>> = names.iter().rev().copied().map(Some).collect();
    assert_eq!(
        order(&whole, &reversed),
        HeaderOrder::Order((0..16_384).rev().collect())
    );
    // One name one code unit longer.
    let long = format!("{}a", names[9]);
    names[9] = &long;
    let past = xml("A1:XFD2", &names);
    let header: Vec<Option<&str>> = names.iter().copied().map(Some).collect();
    assert_eq!(order(&past, &header), HeaderOrder::NotTheNames);
}

#[test]
fn a_part_that_cannot_be_read_again_gives_no_order_and_its_diagnostic() {
    let good = xml("A1:A2", &["a"]);
    let (mut read, table) = opened(&good);
    let header = [Some("a".to_owned())];
    let found = |package: &mut Package<_>, limits: &XmlLimits| {
        let mut diagnostics = Diagnostics::new();
        let order = table.column_order(package, &header, limits, &mut diagnostics);
        assert_eq!(order.unwrap(), None);
        let records = diagnostics.records();
        assert_eq!(records.len(), 1);
        let part = records[0].location.part.as_ref().map(ToString::to_string);
        (records[0].diagnostic.code().to_string(), part)
    };
    let small = XmlLimits {
        max_bytes: Limit::default_of(9),
        ..XmlLimits::default()
    };
    let part = Some("/xl/tables/table1.xml".to_owned());
    assert_eq!(
        found(&mut read, &small),
        ("xml_too_large".to_owned(), part.clone())
    );
    let mut cut = package(&[(1, &good[..good.len() - 3])], RELS);
    assert_eq!(
        found(&mut cut, &XmlLimits::default()),
        ("xml_malformed".to_owned(), part)
    );
    // Another package.
    let (limits, mut diagnostics) = (XmlLimits::default(), Diagnostics::new());
    let missing = table.column_order(&mut package(&[], RELS), &header, &limits, &mut diagnostics);
    assert!(
        matches!(&missing, Err(WriteError::PartMissing { name }) if name == "/xl/tables/table1.xml"),
        "{missing:?}"
    );
}
