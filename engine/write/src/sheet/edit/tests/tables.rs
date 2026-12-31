//! `SheetEdit::tables` on a sheet with more than one relationship to a table
//! part: every relationship to a part gives its table, and the part is read
//! once. `SheetTable::column_names`: the names of the columns of one table, read
//! from its part.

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

/// The part and the `ref` of each table of a sheet whose relationships target
/// the parts of the numbers `targets`, in this order, of the parts `tables`,
/// numbered from 1; and the bytes of the zip read to open the sheet.
fn opened(targets: &[usize], tables: &[String]) -> (Vec<(String, String)>, usize) {
    let relationships: String = (targets.iter().enumerate())
        .map(|(id, number)| {
            format!(
                r#"<Relationship Id="rId{id}" Type="{R}/table" Target="../tables/table{number}.xml"/>"#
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
    let read = Rc::new(Cell::new(0));
    let zip = Counted {
        zip: Cursor::new(zip(&[&sheet("<sheetData/>")], &extra)),
        read: Rc::clone(&read),
    };
    let mut diagnostics = Diagnostics::new();
    let package = Package::open(zip, &Limits::default(), &mut diagnostics);
    let mut package = package.unwrap().unwrap();
    read.set(0);
    let limits = WriteLimits::default();
    let edit = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics);
    assert!(diagnostics.records().is_empty());
    let edit = edit.unwrap().unwrap();
    let found = (edit.tables().iter())
        .map(|found| (found.part.to_string(), found.table.to_string()))
        .collect();
    (found, read.get())
}

#[test]
fn each_relationship_gives_the_table_of_its_part_in_order() {
    let tables = [
        table("A1:A3", 0),
        table("C1:C3", 0),
        table("not a range", 0),
    ];
    let (found, _) = opened(&[2, 1, 3, 2, 3, 2], &tables);
    let one = ("/xl/tables/table1.xml".to_owned(), "A1:A3".to_owned());
    let two = ("/xl/tables/table2.xml".to_owned(), "C1:C3".to_owned());
    assert_eq!(found, [two.clone(), one, two.clone(), two]);
}

#[test]
fn a_part_that_many_relationships_target_is_read_once() {
    let tables = [table("A1:A3", 100_000), table("C1:C3", 100_000)];
    let (_, once) = opened(&[1, 2], &tables);
    let (found, many) = opened(&[1, 2, 1, 2, 1, 2, 2, 1], &tables);
    assert_eq!(found.len(), 8);
    assert!(once > 200_000 && many < once + 100_000, "{once} {many}");
}

/// The package of a sheet with the table part `table`.
fn of_table(table: &str) -> Package<Cursor<Vec<u8>>> {
    let rels = format!(
        r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/table" Target="../tables/table1.xml"/></Relationships>"#
    );
    package(zip(
        &[&sheet("<sheetData/>")],
        &[
            ("xl/worksheets/_rels/sheet1.xml.rels", "", &rels),
            ("xl/tables/table1.xml", TABLE, table),
        ],
    ))
}

#[test]
fn the_names_of_the_columns_are_read_from_the_part_of_the_table() {
    let columns = r#"<tableColumn name="b_x000a_"/><tableColumn name="a"/>"#;
    let xml = table("A1:B3", 0).replace(r#"<tableColumn name="a"/>"#, columns);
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
