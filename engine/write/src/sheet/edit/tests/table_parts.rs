//! `add_table_parts`: the `tableParts` made new or added to, the prefix of the
//! `r:id`, and a part that is refused.

use super::{NS, R, STRICT_NS, refusal, run, sheet, text};

const STRICT_R: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

/// The `Id`s given.
fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// The sheet `xml` after the tables of the relationships `given` are added.
fn added(xml: &str, given: &[&str]) -> String {
    text(xml, |edit| edit.add_table_parts(ids(given)))
}

/// A worksheet of the main namespace that declares `r`, around `body`.
fn related(body: &str) -> String {
    format!(r#"<worksheet xmlns="{NS}" xmlns:r="{R}">{body}</worksheet>"#)
}

#[test]
fn a_part_with_no_tableparts_gets_one_where_the_schema_puts_it() {
    let xml = related(r#"<sheetData/><pageMargins/><legacyDrawing r:id="rId9"/><extLst/>"#);
    let got = text(&xml, |edit| {
        edit.add_table_parts(ids(&["rId1"]));
        edit.add_table_parts(ids(&["r&2", "rId3"]));
    });
    assert_eq!(
        got,
        related(
            r#"<sheetData/><pageMargins/><legacyDrawing r:id="rId9"/><tableParts count="3"><tablePart r:id="rId1"/><tablePart r:id="r&amp;2"/><tablePart r:id="rId3"/></tableParts><extLst/>"#
        )
    );
    // A part whose root is empty has no other child.
    assert_eq!(
        added(
            &format!(r#"<worksheet xmlns="{NS}" xmlns:r="{R}"/>"#),
            &["rId1"]
        ),
        related(r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#)
    );
}

#[test]
fn the_tableparts_of_the_part_is_added_to_and_its_count_is_the_number_written() {
    for (old, new) in [
        (
            r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#,
            r#"<tableParts count="2"><tablePart r:id="rId1"/><tablePart r:id="rId7"/></tableParts>"#,
        ),
        // A `count` that is wrong or is not there.
        (
            r#"<tableParts count="9"><tablePart r:id="rId1"></tablePart><!-- c --><tablePart r:id="rId2"/></tableParts>"#,
            r#"<tableParts count="3"><tablePart r:id="rId1"></tablePart><!-- c --><tablePart r:id="rId2"/><tablePart r:id="rId7"/></tableParts>"#,
        ),
        (
            "<tableParts/>",
            r#"<tableParts count="1"><tablePart r:id="rId7"/></tableParts>"#,
        ),
        (
            "<tableParts></tableParts>",
            r#"<tableParts count="1"><tablePart r:id="rId7"/></tableParts>"#,
        ),
        // A `tablePart` that is not one of this `tableParts` is not counted.
        (
            r#"<tableParts><o:tablePart xmlns:o="urn:o"/><x><tablePart/></x></tableParts>"#,
            r#"<tableParts count="1"><o:tablePart xmlns:o="urn:o"/><x><tablePart/></x><tablePart r:id="rId7"/></tableParts>"#,
        ),
    ] {
        let xml = related(&format!("<sheetData/>{old}<extLst/>"));
        let expected = related(&format!("<sheetData/>{new}<extLst/>"));
        assert_eq!(added(&xml, &["rId7"]), expected, "{old}");
    }
}

#[test]
fn a_new_element_takes_the_prefix_of_the_one_it_is_in() {
    let xml =
        format!(r#"<x:worksheet xmlns:x="{NS}" xmlns:rel="{R}"><x:sheetData/></x:worksheet>"#);
    assert_eq!(
        added(&xml, &["rId1"]),
        format!(
            r#"<x:worksheet xmlns:x="{NS}" xmlns:rel="{R}"><x:sheetData/><x:tableParts count="1"><x:tablePart rel:id="rId1"/></x:tableParts></x:worksheet>"#
        )
    );
    // The `tableParts` has another prefix than the root.
    let xml = format!(
        r#"<worksheet xmlns="{NS}" xmlns:r="{R}"><y:tableParts xmlns:y="{NS}"><y:tablePart r:id="rId1"/></y:tableParts></worksheet>"#
    );
    assert_eq!(
        added(&xml, &["rId2"]),
        format!(
            r#"<worksheet xmlns="{NS}" xmlns:r="{R}"><y:tableParts xmlns:y="{NS}" count="2"><y:tablePart r:id="rId1"/><y:tablePart r:id="rId2"/></y:tableParts></worksheet>"#
        )
    );
}

#[test]
fn a_part_that_declares_no_prefix_for_relationships_gets_one_on_the_tablepart() {
    assert_eq!(
        added(&sheet("<sheetData/>"), &["rId1"]),
        sheet(&format!(
            r#"<sheetData/><tableParts count="1"><tablePart xmlns:r="{R}" r:id="rId1"/></tableParts>"#
        ))
    );
    // `r` stands for the main namespace, and the default namespace is no
    // prefix for an attribute.
    let xml = format!(r#"<r:worksheet xmlns:r="{NS}" xmlns="{R}"></r:worksheet>"#);
    assert_eq!(
        added(&xml, &["rId1"]),
        format!(
            r#"<r:worksheet xmlns:r="{NS}" xmlns="{R}"><r:tableParts count="1"><r:tablePart xmlns:rel="{R}" rel:id="rId1"/></r:tableParts></r:worksheet>"#
        )
    );
    // The `tableParts` takes the prefix of the root for another namespace.
    let old = r#"<tableParts xmlns:r="urn:o"><tablePart/></tableParts>"#;
    let new = format!(
        r#"<tableParts xmlns:r="urn:o" count="2"><tablePart/><tablePart xmlns:r="{R}" r:id="rId1"/></tableParts>"#
    );
    assert_eq!(added(&related(old), &["rId1"]), related(&new));
    // The `tableParts` declares the prefix itself.
    let old = format!(r#"<tableParts xmlns:q="{R}"><tablePart q:id="rId1"/></tableParts>"#);
    let new = format!(
        r#"<tableParts xmlns:q="{R}" count="2"><tablePart q:id="rId1"/><tablePart q:id="rId2"/></tableParts>"#
    );
    assert_eq!(added(&sheet(&old), &["rId2"]), sheet(&new));
}

#[test]
fn a_strict_part_takes_the_strict_namespace_of_relationships() {
    // The Transitional namespace is not the one of a Strict part.
    let root = format!(r#"<worksheet xmlns="{STRICT_NS}" xmlns:r="{R}" xmlns:s="{STRICT_R}">"#);
    assert_eq!(
        added(&format!("{root}</worksheet>"), &["rId1"]),
        format!(r#"{root}<tableParts count="1"><tablePart s:id="rId1"/></tableParts></worksheet>"#)
    );
    let root = format!(r#"<worksheet xmlns="{STRICT_NS}">"#);
    assert_eq!(
        added(&format!("{root}</worksheet>"), &["rId1"]),
        format!(
            r#"{root}<tableParts count="1"><tablePart xmlns:r="{STRICT_R}" r:id="rId1"/></tableParts></worksheet>"#
        )
    );
}

#[test]
fn no_table_leaves_the_part_as_it_was() {
    let xml = related(r#"<tableParts count="9"/><sheetData/>"#);
    assert!(run(&xml, |edit| edit.add_table_parts(Vec::new())).holds(&xml));
}

#[test]
fn a_tableparts_that_is_wrapped_late_or_a_second_one_refuses_the_part() {
    let mc = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    for body in [
        format!(
            r#"<sheetData/><mc:AlternateContent {mc}><mc:Choice Requires="x"><tableParts/></mc:Choice></mc:AlternateContent>"#
        ),
        format!(
            r#"<sheetData/><mc:AlternateContent {mc}><mc:Choice Requires="x"/><mc:Fallback><tableParts/></mc:Fallback></mc:AlternateContent>"#
        ),
        "<tableParts/><tableParts/>".to_owned(),
        "<extLst/><tableParts/>".to_owned(),
    ] {
        let got = refusal(&related(&body), |edit| edit.add_table_parts(ids(&["rId1"])));
        assert!(got.starts_with("xml_schema_invalid "), "{got}");
        assert!(got.contains("tableParts"), "{got}");
        assert!(got.ends_with(" /xl/worksheets/sheet1.xml"), "{got}");
        // The part is not refused when no table is added.
        let kept = text(&related(&body), |edit| {
            edit.set_column_width(1, 1, Some(9.0)).unwrap();
        });
        assert!(kept.contains("<tableParts/>"));
    }
}
