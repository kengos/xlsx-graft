//! The `Id` a relationship added takes, that the `Target` it gets resolves
//! to the part when the package is read back, and the links whose source is a
//! part added by the same edit.

use super::{
    DECLARATION, RELS_NS, TYPES_NS, Text, contents, edit, entries, media, open, open_loose, part,
    written_zip, zip,
};
use crate::{Link, LinkSource, PackageEdit, WriteError};
use std::io::Cursor;

/// The edit of the tests' package whose workbook relationships hold `body`.
fn edit_with(body: &str) -> PackageEdit<'static, Cursor<Vec<u8>>> {
    let mut all = entries();
    all[4].1 = format!(r#"<Relationships xmlns="{RELS_NS}">{body}</Relationships>"#);
    PackageEdit::new(open_loose(zip(&all)))
}

fn link(source: LinkSource) -> Option<Link> {
    Some(Link {
        source,
        rel_type: "urn:t".to_owned(),
    })
}

fn external(id: &str) -> String {
    format!(
        r#"<Relationship Id="{id}" Type="urn:x" Target="https://example.com/{id}" TargetMode="External"/>"#
    )
}

#[test]
fn the_id_is_the_least_rid_number_no_relationship_of_the_source_has() {
    let body = format!(
        "{}{}{}{}",
        external("rId1"),
        external("rId3"),
        external("abc"),
        external("RID2")
    );
    let mut edit = edit_with(&body);
    let from = || link(LinkSource::Part(part("/xl/workbook.xml")));
    let mut ids = Vec::new();
    for index in 0..3 {
        let name = part(&format!("/new{index}.xml"));
        ids.push(
            edit.add(
                name,
                media("application/xml"),
                Box::new(Text("<x/>")),
                from(),
            )
            .unwrap(),
        );
    }
    let ids: Vec<Option<&str>> = ids.iter().map(Option::as_deref).collect();
    assert_eq!(ids, [Some("rId2"), Some("rId4"), Some("rId5")]);
    let bytes = written_zip(edit);
    let rels = &contents(&bytes)[4].1;
    assert!(
        rels.contains(r#"<Relationship Id="rId2" Type="urn:t" Target="../new0.xml"/>"#),
        "{rels}"
    );
    assert!(rels.ends_with(
        r#"<Relationship Id="rId5" Type="urn:t" Target="../new2.xml"/></Relationships>"#
    ));
}

#[test]
fn each_source_numbers_its_own_ids() {
    let mut edit = edit_with("");
    let id = |edit: &mut PackageEdit<'_, Cursor<Vec<u8>>>, name: &str, source: LinkSource| {
        edit.add(
            part(name),
            media("application/xml"),
            Box::new(Text("<x/>")),
            link(source),
        )
        .unwrap()
    };
    // The package's own relationships have rId1 and rId2; the sheet's has rId1.
    assert_eq!(
        id(&mut edit, "/a.xml", LinkSource::Package).as_deref(),
        Some("rId3")
    );
    assert_eq!(
        id(
            &mut edit,
            "/b.xml",
            LinkSource::Part(part("/xl/workbook.xml"))
        )
        .as_deref(),
        Some("rId1")
    );
    assert_eq!(
        id(
            &mut edit,
            "/c.xml",
            LinkSource::Part(part("/XL/worksheets/sheet1.xml"))
        )
        .as_deref(),
        Some("rId2")
    );
    assert_eq!(
        id(&mut edit, "/d.xml", LinkSource::Package).as_deref(),
        Some("rId4")
    );
    assert_eq!(
        id(
            &mut edit,
            "/e.xml",
            LinkSource::Part(part("/xl/workbook.xml"))
        )
        .as_deref(),
        Some("rId2")
    );
}

#[test]
fn the_target_of_each_relationship_resolves_to_the_part_added() {
    let mut edit = edit_with("");
    let names = [
        ("/xl/worksheets/sheet2.xml", "/xl/workbook.xml"),
        ("/xl/workbook2.xml", "/xl/workbook.xml"),
        ("/docProps/core.xml", "/xl/workbook.xml"),
        ("/xl/a:b.xml", "/xl/workbook.xml"),
        ("/シート/一.xml", "/xl/workbook.xml"),
        ("/xl/worksheets/a.xml", "/xl/worksheets/sheet1.xml"),
        ("/xl/c.xml", "/xl/worksheets/sheet1.xml"),
    ];
    for (name, source) in names {
        let link = link(LinkSource::Part(part(source)));
        edit.add(
            part(name),
            media("application/xml"),
            Box::new(Text("<x/>")),
            link,
        )
        .unwrap();
    }
    let package = open_loose(written_zip(edit));
    let targets = |source: &str| -> Vec<String> {
        let part = package.part(source).unwrap();
        part.relationships()
            .iter()
            .map(|relationship| match relationship.target() {
                xlsx_graft_package::Target::Internal(index) => {
                    package.parts()[*index].name().to_string()
                }
                xlsx_graft_package::Target::External(target) => target.clone(),
            })
            .collect()
    };
    assert_eq!(
        targets("/xl/workbook.xml"),
        [
            "/xl/worksheets/sheet2.xml",
            "/xl/workbook2.xml",
            "/docProps/core.xml",
            "/xl/a:b.xml",
            "/シート/一.xml"
        ]
    );
    assert_eq!(
        targets("/xl/worksheets/sheet1.xml"),
        ["https://example.com/", "/xl/worksheets/a.xml", "/xl/c.xml"]
    );
}

/// Adds the part `name`, linked from the part `source` when one is given.
fn add(
    edit: &mut PackageEdit<'_, Cursor<Vec<u8>>>,
    name: &str,
    source: Option<&str>,
) -> Result<Option<String>, WriteError> {
    edit.add(
        part(name),
        media("application/xml"),
        Box::new(Text("<x/>")),
        source.and_then(|source| link(LinkSource::Part(part(source)))),
    )
}

#[test]
fn a_part_added_by_the_edit_is_the_source_of_links_in_a_relationships_part_of_its_own() {
    let mut edit = edit();
    let workbook = Some("/xl/workbook.xml");
    let sheet = "/xl/worksheets/sheet2.xml";
    assert_eq!(
        add(&mut edit, sheet, workbook).unwrap().as_deref(),
        Some("rId2")
    );
    assert_eq!(
        add(&mut edit, "/xl/tables/table1.xml", Some(sheet))
            .unwrap()
            .as_deref(),
        Some("rId1")
    );
    // The source in another letter case is the same part, and the
    // Relationships part takes the name as the part was added.
    assert_eq!(
        add(
            &mut edit,
            "/xl/tables/table2.xml",
            Some("/XL/Worksheets/SHEET2.xml")
        )
        .unwrap()
        .as_deref(),
        Some("rId2")
    );
    let bytes = written_zip(edit);
    let written = contents(&bytes);
    let over =
        |name: &str, kind: &str| format!(r#"<Override PartName="{name}" ContentType="{kind}"/>"#);
    let types = entries()[0].1.replace(
        "</Types>",
        &format!(
            "{}{}{}{}</Types>",
            over(sheet, "application/xml"),
            over("/xl/tables/table1.xml", "application/xml"),
            over("/xl/tables/table2.xml", "application/xml"),
            over(
                "/xl/worksheets/_rels/sheet2.xml.rels",
                "application/vnd.openxmlformats-package.relationships+xml"
            ),
        ),
    );
    assert!(types.starts_with(&format!(r#"{DECLARATION}<Types xmlns="{TYPES_NS}">"#)));
    assert_eq!(written[0].1, types);
    let rels = concat!(
        r#"<Relationship Id="rId1" Type="urn:t" Target="../tables/table1.xml"/>"#,
        r#"<Relationship Id="rId2" Type="urn:t" Target="../tables/table2.xml"/>"#,
    );
    let added: Vec<(&str, &str)> = (written[7..].iter())
        .map(|(name, content)| (name.as_str(), content.as_str()))
        .collect();
    assert_eq!(
        added,
        [
            ("xl/worksheets/sheet2.xml", "<x/>"),
            ("xl/tables/table1.xml", "<x/>"),
            ("xl/tables/table2.xml", "<x/>"),
            (
                "xl/worksheets/_rels/sheet2.xml.rels",
                format!(r#"{DECLARATION}<Relationships xmlns="{RELS_NS}">{rels}</Relationships>"#)
                    .as_str()
            ),
        ]
    );
    // Read back without a diagnostic.
    open(bytes);
}

#[test]
fn a_removed_part_and_a_part_that_is_nowhere_are_no_source_of_a_link() {
    let mut edit = edit();
    add(
        &mut edit,
        "/xl/worksheets/sheet2.xml",
        Some("/xl/workbook.xml"),
    )
    .unwrap();
    edit.remove(&part("/xl/worksheets/sheet1.xml")).unwrap();
    let missing = |result: Result<Option<String>, WriteError>, name: &str| {
        assert!(
            matches!(&result, Err(WriteError::PartMissing { name: n }) if n == name),
            "{result:?}"
        );
    };
    let new = "/xl/tables/table1.xml";
    for source in [
        "/xl/worksheets/sheet1.xml",
        "/xl/worksheets/sheet3.xml",
        // The part being added is not yet a part of the edit.
        "/xl/tables/table1.xml",
    ] {
        missing(add(&mut edit, new, Some(source)), source);
    }
    // Nothing changed: the name is still free.
    add(&mut edit, new, Some("/xl/worksheets/sheet2.xml")).unwrap();
}

#[test]
fn a_link_from_a_part_added_is_refused_when_its_relationships_part_has_no_free_name() {
    let mut edit = edit();
    add(&mut edit, "/xl/new/_rels", None).unwrap();
    add(&mut edit, "/xl/new/a.xml", None).unwrap();
    let result = add(&mut edit, "/b.xml", Some("/xl/new/a.xml"));
    assert!(
        matches!(&result, Err(WriteError::PartExists { name }) if name == "/xl/new/_rels/a.xml.rels"),
        "{result:?}"
    );
}
