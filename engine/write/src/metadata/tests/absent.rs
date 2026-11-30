//! `dynamic_array` on a workbook that has no metadata part to read: the part
//! Excel writes for one dynamic array is added with a relationship and an
//! `Override`, in the workbook's folder and in the workbook's flavor; and the
//! relationships that give it no part.

use super::{Book, KIND, MAIN, MEDIA, STRICT, STRICT_KIND, excel_part, fixture, run, try_run};
use crate::blank::{Defaults, package};
use crate::{WriteError, WriteLimits};
use xlsx_graft_diagnostics::Diagnostics;

#[test]
fn a_workbook_with_no_metadata_part_gets_the_part_excel_writes_numbered_1() {
    let run = run(Book::bare().zip());
    assert_eq!(run.number.map(|number| number.get()), Some(1));
    assert_eq!(run.part("xl/metadata.xml").unwrap(), excel_part());
    let rels = run.part("xl/_rels/workbook.xml.rels").unwrap();
    assert!(
        rels.contains(&format!(
            r#"<Relationship Id="rId2" Type="{KIND}" Target="metadata.xml"/>"#
        )),
        "{rels}"
    );
    let types = run.part("[Content_Types].xml").unwrap();
    assert!(
        types.contains(&format!(
            r#"<Override PartName="/xl/metadata.xml" ContentType="{MEDIA}"/>"#
        )),
        "{types}"
    );
}

#[test]
fn a_strict_workbook_gets_the_part_and_the_relationship_in_the_strict_flavor() {
    let book = Book {
        strict: true,
        ..Book::bare()
    };
    let run = run(book.zip());
    assert_eq!(run.number.map(|number| number.get()), Some(1));
    assert_eq!(
        run.part("xl/metadata.xml").unwrap(),
        excel_part().replacen(MAIN, STRICT, 1)
    );
    let rels = run.part("xl/_rels/workbook.xml.rels").unwrap();
    assert!(rels.contains(&format!(r#"Type="{STRICT_KIND}" Target="metadata.xml""#)));
}

#[test]
fn the_part_is_added_in_the_folder_of_the_workbook() {
    let book = Book {
        folder: "",
        ..Book::bare()
    };
    let run = run(book.zip());
    assert_eq!(run.part("metadata.xml").unwrap(), excel_part());
}

#[test]
fn the_built_in_blank_workbook_gets_the_part() {
    let package = package(&Defaults::default()).unwrap();
    let run = super::try_run_with(package, &WriteLimits::default()).unwrap();
    assert_eq!(run.number.map(|number| number.get()), Some(1));
    assert_eq!(run.part("xl/metadata.xml").unwrap(), excel_part());
}

#[test]
fn a_workbook_of_excel_with_no_metadata_part_gets_it_and_keeps_its_other_entries() {
    let run = run(fixture("merged.xlsx"));
    assert_eq!(run.number.map(|number| number.get()), Some(1));
    assert_eq!(run.part("xl/metadata.xml").unwrap(), excel_part());
}

#[test]
fn a_part_named_metadata_that_no_relationship_names_makes_the_call_fail_with_part_exists() {
    let mut book = Book::with("<metadata/>");
    book.rels.clear();
    let error = try_run(book.zip()).err().unwrap();
    assert!(matches!(error, WriteError::PartExists { ref name } if name == "/xl/metadata.xml"));
}

#[test]
fn only_relationships_to_targets_outside_the_package_give_metadata_unreadable() {
    let mut book = Book::bare();
    book.rels = format!(
        r#"<Relationship Id="rId9" Type="{KIND}" Target="https://example.com/metadata.xml" TargetMode="External"/>"#
    );
    let error = try_run(book.zip()).err().unwrap();
    assert!(
        matches!(error, WriteError::MetadataUnreadable { ref name } if name == "https://example.com/metadata.xml"),
        "{error:?}"
    );
}

#[test]
fn the_first_relationship_inside_the_package_is_read_beside_an_external_one() {
    let mut book = Book::with(&super::excel_part());
    book.rels = format!(
        r#"<Relationship Id="rId8" Type="{KIND}" Target="https://example.com/metadata.xml" TargetMode="External"/>{}"#,
        book.rels
    );
    let (number, _, copied) = given_book(&book);
    assert_eq!(number, 1);
    assert!(copied);
}

/// [`given`] for a book that is not made by `Book::with`.
fn given_book(book: &Book<'_>) -> (u32, String, bool) {
    let run = run(book.zip());
    let text = book.parts[0].1.clone();
    let part = run.part("xl/metadata.xml").unwrap();
    (run.number.unwrap().get(), part, run.holds(&text))
}

#[test]
fn a_relationship_of_another_type_is_not_a_metadata_part() {
    let mut book = Book::bare();
    book.rels = r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme.xml"/>"#.to_owned();
    book.parts.push(("theme.xml", "<theme/>".to_owned()));
    let run = run(book.zip());
    assert_eq!(run.number.map(|number| number.get()), Some(1));
    assert_eq!(run.part("xl/metadata.xml").unwrap(), excel_part());
}

#[test]
fn a_workbook_that_cannot_be_read_gives_none_and_a_diagnostic() {
    let mut bytes = Book::bare().zip();
    // The root is no longer closed and the CRC-32 no longer matches.
    let at = (0..bytes.len())
        .find(|&at| bytes[at..].starts_with(b"</workbook>"))
        .unwrap();
    bytes[at + 2] = b'W';
    let mut diagnostics = Diagnostics::new();
    let package = super::package(bytes);
    let mut edit = crate::PackageEdit::new(package);
    let found = super::dynamic_array(&mut edit, &WriteLimits::default(), &mut diagnostics);
    assert_eq!(found.unwrap(), None);
    assert!(!diagnostics.records().is_empty());
}

#[test]
fn built_returns_the_value_and_turns_an_err_into_part_exists_naming_the_name() {
    let error = crate::metadata::built(Err::<(), _>(()), "/x").unwrap_err();
    assert!(matches!(error, WriteError::PartExists { name } if name == "/x"));
    assert_eq!(crate::metadata::built(Ok::<_, ()>(1), "/x").unwrap(), 1);
    assert!(xlsx_graft_package::ContentType::parse(crate::metadata::MEDIA).is_some());
}
