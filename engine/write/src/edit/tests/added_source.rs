//! A link whose source is a part added by an earlier call of the same edit:
//! the Relationships part made for it, the `Id`s it takes, and the sources
//! refused.

use super::{DECLARATION, RELS_NS, Text, contents, edit, found, media, part, reread, written_zip};
use crate::{Link, LinkSource, PackageEdit, WriteError};
use std::io::Cursor;

type Edit = PackageEdit<'static, Cursor<Vec<u8>>>;

/// Adds `name`, linked from the part `source` when there is one.
fn add(edit: &mut Edit, name: &str, source: Option<&str>) -> Result<Option<String>, WriteError> {
    let link = source.map(|source| Link {
        source: LinkSource::Part(part(source)),
        rel_type: "urn:t".to_owned(),
    });
    edit.add(
        part(name),
        media("application/xml"),
        Box::new(Text("<x/>")),
        link,
    )
}

fn missing(result: Result<Option<String>, WriteError>, name: &str) {
    match result {
        Err(WriteError::PartMissing { name: source }) => assert_eq!(source, name),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_part_added_is_the_source_of_links_in_a_relationships_part_made_for_it() {
    let mut edit = edit();
    add(&mut edit, "/xl/worksheets/sheet2.xml", None).unwrap();
    let source = Some("/xl/worksheets/sheet2.xml");
    let one = add(&mut edit, "/xl/tables/table1.xml", source).unwrap();
    // The source spelled in another letter case is the same part.
    let two = add(
        &mut edit,
        "/xl/tables/table2.xml",
        Some("/XL/Worksheets/SHEET2.XML"),
    )
    .unwrap();
    assert_eq!(
        (one.as_deref(), two.as_deref()),
        (Some("rId1"), Some("rId2"))
    );
    let bytes = written_zip(edit);
    let all = contents(&bytes);
    let rels = format!(
        concat!(
            "{decl}",
            r#"<Relationships xmlns="{ns}">"#,
            r#"<Relationship Id="rId1" Type="urn:t" Target="../tables/table1.xml"/>"#,
            r#"<Relationship Id="rId2" Type="urn:t" Target="../tables/table2.xml"/>"#,
            "</Relationships>"
        ),
        decl = DECLARATION,
        ns = RELS_NS
    );
    assert_eq!(
        all.last().unwrap(),
        &("xl/worksheets/_rels/sheet2.xml.rels".to_owned(), rels)
    );
    assert!(all[0].1.ends_with(concat!(
        r#"<Override PartName="/xl/worksheets/_rels/sheet2.xml.rels" "#,
        r#"ContentType="application/vnd.openxmlformats-package.relationships+xml"/></Types>"#
    )));
    // Read back, each table is targeted by the sheet; only the sheet, which
    // nothing links to, is unreferenced.
    assert_eq!(
        found(&reread(&bytes)),
        ["part_unreferenced /xl/worksheets/sheet2.xml"]
    );
}

#[test]
fn a_part_added_that_is_linked_to_is_the_source_of_its_own_links() {
    let mut edit = edit();
    let workbook = add(
        &mut edit,
        "/xl/worksheets/sheet2.xml",
        Some("/xl/workbook.xml"),
    );
    assert_eq!(workbook.unwrap().as_deref(), Some("rId2"));
    let table = add(
        &mut edit,
        "/xl/tables/table1.xml",
        Some("/xl/worksheets/sheet2.xml"),
    );
    assert_eq!(table.unwrap().as_deref(), Some("rId1"));
    assert_eq!(found(&reread(&written_zip(edit))), Vec::<String>::new());
}

#[test]
fn a_source_that_is_neither_in_the_package_nor_added_before_is_missing() {
    let mut edit = edit();
    missing(
        add(&mut edit, "/a.xml", Some("/xl/later.xml")),
        "/xl/later.xml",
    );
    // A part is not the source of its own link: it is not added yet.
    missing(add(&mut edit, "/a.xml", Some("/a.xml")), "/a.xml");
    edit.remove(&part("/xl/worksheets/sheet1.xml")).unwrap();
    missing(
        add(&mut edit, "/a.xml", Some("/xl/worksheets/sheet1.xml")),
        "/xl/worksheets/sheet1.xml",
    );
    // Nothing changed: the names refused are free, and only the removal and
    // the parts added after it are written.
    add(&mut edit, "/xl/later.xml", None).unwrap();
    let id = add(&mut edit, "/a.xml", Some("/xl/later.xml")).unwrap();
    assert_eq!(id.as_deref(), Some("rId1"));
    let all = contents(&written_zip(edit));
    let names: Vec<&str> = all.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "[Content_Types].xml",
            "_rels/.rels",
            "docProps/app.xml",
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "xl/later.xml",
            "a.xml",
            "xl/_rels/later.xml.rels",
        ]
    );
    let rels = format!(
        concat!(
            "{decl}",
            r#"<Relationships xmlns="{ns}">"#,
            r#"<Relationship Id="rId1" Type="urn:t" Target="../a.xml"/>"#,
            "</Relationships>"
        ),
        decl = DECLARATION,
        ns = RELS_NS
    );
    assert_eq!(all.last().unwrap().1, rels);
}
