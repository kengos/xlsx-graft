//! `PackageEdit::link_external` and `PackageEdit::unlink`: a relationship to
//! something outside the package added, and one of the package left out.

use super::{Text, content, contents, edit, entries, media, open_loose, part, written_zip};
use crate::{Link, LinkSource, WriteError};
use xlsx_graft_package::Target;

const LINK: &str = "urn:hyperlink";

fn sheet() -> LinkSource {
    LinkSource::Part(part("/xl/worksheets/sheet1.xml"))
}

fn workbook() -> LinkSource {
    LinkSource::Part(part("/xl/workbook.xml"))
}

const SHEET_RELS: &str = "xl/worksheets/_rels/sheet1.xml.rels";

#[test]
fn a_relationship_to_the_outside_is_written_after_the_others_with_its_target_escaped() {
    let mut edit = edit();
    let id = edit
        .link_external(sheet(), LINK, "https://example.com/?a=1&b=2".to_owned())
        .unwrap();
    assert_eq!(id, "rId2");
    let next = edit.link_external(sheet(), LINK, "mailto:a@example.com".to_owned());
    assert_eq!(next.unwrap(), "rId3");
    let bytes = written_zip(edit);
    let expected = entries()[6].1.replace(
        "</Relationships>",
        concat!(
            r#"<Relationship Id="rId2" Type="urn:hyperlink" Target="https://example.com/?a=1&amp;b=2" TargetMode="External"/>"#,
            r#"<Relationship Id="rId3" Type="urn:hyperlink" Target="mailto:a@example.com" TargetMode="External"/>"#,
            "</Relationships>"
        ),
    );
    assert_eq!(content(&bytes, SHEET_RELS), expected);
    // Nothing else changes.
    assert_eq!(contents(&bytes)[..6], entries()[..6]);
}

#[test]
fn a_part_added_gets_a_relationships_part_for_its_external_relationships() {
    let mut edit = edit();
    let name = part("/xl/worksheets/sheet2.xml");
    let link = Link {
        source: workbook(),
        rel_type: "urn:sheet".to_owned(),
    };
    let writer = Box::new(Text("<worksheet/>"));
    edit.add(name.clone(), media("application/xml"), writer, Some(link))
        .unwrap();
    let source = || LinkSource::Part(name.clone());
    for (at, target) in ["https://a.example/", "https://b.example/"]
        .iter()
        .enumerate()
    {
        let id = edit.link_external(source(), LINK, (*target).to_owned());
        assert_eq!(id.unwrap(), format!("rId{}", at + 1));
    }
    let bytes = written_zip(edit);
    assert_eq!(
        content(&bytes, "xl/worksheets/_rels/sheet2.xml.rels"),
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            "\r\n",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId1" Type="urn:hyperlink" Target="https://a.example/" TargetMode="External"/>"#,
            r#"<Relationship Id="rId2" Type="urn:hyperlink" Target="https://b.example/" TargetMode="External"/>"#,
            "</Relationships>"
        )
    );
    let package = open_loose(bytes);
    let sheet = package.part("/xl/worksheets/sheet2.xml").unwrap();
    let target = sheet.relationships()[1].target();
    assert!(matches!(target, Target::External(to) if to == "https://b.example/"));
}

#[test]
fn relationships_of_two_sources_that_take_turns_keep_the_order_of_the_calls() {
    let mut edit = edit();
    for (source, target) in [
        (sheet(), "urn:a"),
        (workbook(), "urn:b"),
        (sheet(), "urn:c"),
        (LinkSource::Package, "urn:d"),
    ] {
        edit.link_external(source, LINK, target.to_owned()).unwrap();
    }
    let bytes = written_zip(edit);
    let rels = content(&bytes, SHEET_RELS);
    let (a, c) = (rels.find("urn:a").unwrap(), rels.find("urn:c").unwrap());
    assert!(a < c, "{rels}");
    assert!(rels.contains(r#"Id="rId3" Type="urn:hyperlink" Target="urn:c""#));
    assert!(content(&bytes, "xl/_rels/workbook.xml.rels").contains("urn:b"));
    assert!(content(&bytes, "_rels/.rels").contains("urn:d"));
}

#[test]
fn a_relationship_unlinked_is_left_out_and_its_id_is_not_given_again() {
    let mut edit = edit();
    edit.unlink(sheet(), "rId1").unwrap();
    let id = edit.link_external(sheet(), LINK, "urn:new".to_owned());
    assert_eq!(id.unwrap(), "rId2");
    let bytes = written_zip(edit);
    let expected = entries()[6].1.replace(
        r#"<Relationship Id="rId1" Type="urn:link" Target="https://example.com/" TargetMode="External"/>"#,
        r#"<Relationship Id="rId2" Type="urn:hyperlink" Target="urn:new" TargetMode="External"/>"#,
    );
    assert_eq!(content(&bytes, SHEET_RELS), expected);
}

#[test]
fn relationships_unlinked_are_left_out_of_each_source() {
    let mut edit = edit();
    edit.unlink(LinkSource::Package, "rId2").unwrap();
    edit.unlink(sheet(), "rId1").unwrap();
    edit.unlink(sheet(), "rId1").unwrap();
    let package = open_loose(written_zip(edit));
    assert_eq!(package.relationships().len(), 1);
    let sheet = package.part("/xl/worksheets/sheet1.xml").unwrap();
    assert!(sheet.relationships().is_empty());
}

#[test]
fn an_id_the_source_does_not_have_in_the_package_changes_nothing() {
    let mut edit = edit();
    edit.unlink(sheet(), "rId9").unwrap();
    // One an earlier call added stays.
    let id = edit.link_external(workbook(), LINK, "urn:a".to_owned());
    edit.unlink(workbook(), &id.unwrap()).unwrap();
    let bytes = written_zip(edit);
    assert_eq!(content(&bytes, SHEET_RELS), entries()[6].1);
    assert!(content(&bytes, "xl/_rels/workbook.xml.rels").contains("urn:a"));
}

#[test]
fn an_id_of_a_source_with_no_relationships_part_changes_nothing() {
    let mut edit = edit();
    edit.unlink(LinkSource::Part(part("/docProps/app.xml")), "rId1")
        .unwrap();
    assert_eq!(contents(&written_zip(edit)), entries());
}

#[test]
fn a_target_that_is_empty_or_not_xml_text_is_refused() {
    let mut edit = edit();
    for target in ["", "https://example.com/\u{1}"] {
        let error = edit.link_external(sheet(), LINK, target.to_owned());
        assert!(matches!(
            error.unwrap_err(),
            WriteError::RelationshipTargetInvalid { target: held } if held == target
        ));
    }
    let error = edit.link_external(sheet(), "a\u{1}", "urn:a".to_owned());
    let error = error.unwrap_err();
    assert!(matches!(error, WriteError::RelationshipTypeInvalid { .. }));
    assert_eq!(contents(&written_zip(edit)), entries());
}

#[test]
fn a_source_the_package_does_not_have_is_refused() {
    let mut edit = edit();
    let missing = || LinkSource::Part(part("/xl/worksheets/sheet9.xml"));
    let error = edit.link_external(missing(), LINK, "urn:a".to_owned());
    let error = error.unwrap_err();
    assert!(matches!(error, WriteError::PartMissing { .. }));
    let error = edit.unlink(missing(), "rId1").unwrap_err();
    assert!(matches!(error, WriteError::PartMissing { .. }));
}
