//! `SheetEdit::tables` on a sheet with more than one relationship to a table
//! part: the part gives one table and is read once, and the range of the table
//! cannot be changed. `SheetTable::column_names`: the names of the columns of
//! one table, read from its part.

use super::{R, REL, SHEET, TABLE, package, part, sheet, zip};
use crate::sheet::SheetEdit;
use crate::{WriteError, WriteLimits};
use std::cell::Cell;
use std::io::{Cursor, Read, Result, Seek, SeekFrom};
use std::rc::Rc;
use xlsx_graft_diagnostics::{Diagnostics, Location};
use xlsx_graft_package::{Limits, Package};

/// A zip that counts the bytes read of it.
struct Counted {
    zip: Cursor<Vec<u8>>,
    read: Rc<Cell<usize>>,
}

impl Read for Counted {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        let read = self.zip.read(out)?;
        self.read.set(self.read.get() + read);
        Ok(read)
    }
}

impl Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> Result<u64> {
        self.zip.seek(to)
    }
}

/// A table part on `range`, with a comment of `padding` characters.
fn table(range: &str, padding: usize) -> String {
    let (ns, text) = (super::NS, "x".repeat(padding));
    format!(
        r#"<table xmlns="{ns}" ref="{range}"><!--{text}--><tableColumns><tableColumn name="a"/></tableColumns></table>"#
    )
}

/// The zip of a sheet whose relationships target the parts of the numbers
/// `targets`, in this order, of the parts `tables`, numbered from 1.
fn book(targets: &[usize], tables: &[String]) -> Cursor<Vec<u8>> {
    let targets: Vec<(&str, usize)> = targets.iter().map(|number| ("table", *number)).collect();
    book_of_types(&targets, tables)
}

/// As [`book`], with the last segment of the type of each relationship before
/// the number of the part it targets.
fn book_of_types(targets: &[(&str, usize)], tables: &[String]) -> Cursor<Vec<u8>> {
    let relationships: String = (targets.iter().enumerate())
        .map(|(id, (kind, number))| {
            format!(
                r#"<Relationship Id="rId{id}" Type="{R}/{kind}" Target="../tables/table{number}.xml"/>"#
            )
        })
        .collect();
    let rels = format!(r#"<Relationships xmlns="{REL}">{relationships}</Relationships>"#);
    let names: Vec<String> = (1..=tables.len())
        .map(|number| format!("xl/tables/table{number}.xml"))
        .collect();
    let mut extra = vec![("xl/worksheets/_rels/sheet1.xml.rels", "", rels.as_str())];
    extra.extend(
        (names.iter().zip(tables)).map(|(name, table)| (name.as_str(), TABLE, table.as_str())),
    );
    Cursor::new(zip(&[&sheet("<sheetData/>")], &extra))
}

/// The part and the `ref` of each table of the sheet of `package`, and whether
/// the range can be changed.
fn tables_of<Z: Read + Seek>(package: &mut Package<Z>) -> Vec<(String, String, bool)> {
    let (limits, mut diagnostics) = (WriteLimits::default(), Diagnostics::new());
    let edit = SheetEdit::open(package, &part(SHEET), &limits, &mut diagnostics);
    assert!(diagnostics.records().is_empty());
    (edit.unwrap().unwrap().tables().iter())
        .map(|found| {
            let (part, range) = (found.part.to_string(), found.table.to_string());
            (part, range, found.resizable)
        })
        .collect()
}

#[test]
fn each_part_gives_one_table_in_the_order_of_the_first_relationship_to_it() {
    let tables = [
        table("A1:A3", 0),
        table("C1:C3", 0),
        table("not a range", 0),
    ];
    let mut book = package(book(&[2, 1, 3, 2, 3, 2], &tables).into_inner());
    let one = ("/xl/tables/table1.xml".to_owned(), "A1:A3".to_owned(), true);
    let two = (
        "/xl/tables/table2.xml".to_owned(),
        "C1:C3".to_owned(),
        false,
    );
    assert_eq!(tables_of(&mut book), [two, one]);
}

#[test]
fn a_table_whose_part_another_relationship_targets_is_not_resizable() {
    for (targets, resizable) in [
        (vec![("table", 1)], true),
        (vec![("table", 1), ("table", 1)], false),
        // The other relationship is not that of a table.
        (vec![("table", 1), ("drawing", 1)], false),
    ] {
        let book = book_of_types(&targets, &[table("A1:A3", 0)]);
        let found = tables_of(&mut package(book.into_inner()));
        let part = "/xl/tables/table1.xml".to_owned();
        assert_eq!(
            found,
            [(part, "A1:A3".to_owned(), resizable)],
            "{targets:?}"
        );
    }
}

/// The number of the tables of the sheet of `zip`, and the bytes of the zip
/// read to open the sheet.
fn read_to_open(zip: Cursor<Vec<u8>>) -> (usize, usize) {
    let read = Rc::new(Cell::new(0));
    let counted = Counted {
        zip,
        read: Rc::clone(&read),
    };
    let package = Package::open(counted, &Limits::default(), &mut Diagnostics::new());
    let mut package = package.unwrap().unwrap();
    read.set(0);
    (tables_of(&mut package).len(), read.get())
}

#[test]
fn a_part_that_many_relationships_target_is_read_once() {
    let tables = [table("A1:A3", 100_000), table("C1:C3", 100_000)];
    let (_, once) = read_to_open(book(&[1, 2], &tables));
    let (found, many) = read_to_open(book(&[1, 2, 1, 2, 1, 2, 2, 1], &tables));
    assert_eq!(found, 2);
    assert!(once > 200_000 && many < once + 100_000, "{once} {many}");
}

#[test]
fn the_names_of_the_columns_are_read_from_the_part_of_the_table() {
    let columns = r#"<tableColumn name="b_x000a_"/><tableColumn name="a"/>"#;
    let xml = table("A1:B3", 0).replace(r#"<tableColumn name="a"/>"#, columns);
    let of_table = |xml: &str| package(book(&[1], &[xml.to_owned()]).into_inner());
    let mut book = of_table(&xml);
    let (limits, mut diagnostics) = (WriteLimits::default(), Diagnostics::new());
    let edit = SheetEdit::open(&mut book, &part(SHEET), &limits, &mut diagnostics);
    let edit = edit.unwrap().unwrap();
    let table = &edit.tables()[0];
    let names = table.column_names(&mut book, &limits, &mut diagnostics);
    assert_eq!(names.unwrap().unwrap(), ["b\n", "a"]);
    assert!(diagnostics.records().is_empty());

    // A package whose part is not well formed, and one that has no such part.
    let names = table.column_names(&mut of_table("<table>"), &limits, &mut diagnostics);
    assert_eq!(names.unwrap(), None);
    let [record] = diagnostics.records() else {
        panic!("{:?}", diagnostics.records());
    };
    assert_eq!(
        record.location,
        Location::default().with_part("/xl/tables/table1.xml")
    );
    let mut other = package(zip(&[&sheet("<sheetData/>")], &[]));
    let error = table.column_names(&mut other, &limits, &mut diagnostics);
    assert!(
        matches!(error, Err(WriteError::PartMissing { name }) if name == "/xl/tables/table1.xml")
    );
}
