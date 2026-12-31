//! `add_table_part`: the `tablePart` added to the `tableParts` of the part or
//! to a new one, its `count`, the prefix its `r:id` has, and what is refused.

use super::wrapped::MC;
use super::{NS, R, SHEET, STRICT_NS as STRICT, refusal, run, sheet, text};
use crate::sheet::SheetEdit;

const STRICT_R: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

fn add(edit: &mut SheetEdit) {
    edit.add_table_part("rId7".to_owned());
}

/// A worksheet whose root has the attributes `root`.
fn rooted(root: &str, body: &str) -> String {
    format!("<worksheet {root}>{body}</worksheet>")
}

#[test]
fn a_part_with_no_table_parts_gets_one_where_the_schema_puts_it() {
    let root = format!(r#"xmlns="{NS}" xmlns:r="{R}""#);
    let xml = |parts: &str| {
        rooted(
            &root,
            &format!("<sheetData/><pageMargins/>{parts}<extLst/>"),
        )
    };
    assert_eq!(
        text(&xml(""), add),
        xml(r#"<tableParts count="1"><tablePart r:id="rId7"/></tableParts>"#)
    );
    let two = text(&xml(""), |edit| {
        add(edit);
        edit.add_table_part("rId9".to_owned());
    });
    assert_eq!(
        two,
        xml(
            r#"<tableParts count="2"><tablePart r:id="rId7"/><tablePart r:id="rId9"/></tableParts>"#
        )
    );
}

#[test]
fn a_table_part_is_added_before_the_end_of_the_table_parts_and_all_are_counted() {
    let root = format!(r#"xmlns="{NS}" xmlns:r="{R}""#);
    let one = r#"<tablePart r:id="rId1"/>"#;
    let new = r#"<tablePart r:id="rId7"/>"#;
    for (before, after) in [
        (
            format!(r#"<tableParts count="1">{one}</tableParts>"#),
            format!(r#"<tableParts count="2">{one}{new}</tableParts>"#),
        ),
        // A `count` that is wrong, or left out, is corrected.
        (
            format!(
                r#"<tableParts count="9">{one}<tablePart r:id="rId2"></tablePart> </tableParts>"#
            ),
            format!(
                r#"<tableParts count="3">{one}<tablePart r:id="rId2"></tablePart> {new}</tableParts>"#
            ),
        ),
        (
            format!("<tableParts><!--c-->{one}</tableParts>"),
            format!(r#"<tableParts count="2"><!--c-->{one}{new}</tableParts>"#),
        ),
        // Only a `tablePart` is counted, and only in the `tableParts`.
        (
            format!(r#"<drawing>{one}</drawing><tableParts count="1">{one}<x/></tableParts>"#),
            format!(r#"<drawing>{one}</drawing><tableParts count="2">{one}<x/>{new}</tableParts>"#),
        ),
        (
            r#"<tableParts count="0"/>"#.to_owned(),
            format!(r#"<tableParts count="1">{new}</tableParts>"#),
        ),
        (
            "<tableParts></tableParts>".to_owned(),
            format!(r#"<tableParts count="1">{new}</tableParts>"#),
        ),
    ] {
        let xml = |parts: &str| rooted(&root, &format!("<sheetData/>{parts}<extLst/>"));
        assert_eq!(text(&xml(&before), add), xml(&after), "{before}");
    }
}

#[test]
fn the_prefixes_are_the_ones_the_part_binds() {
    // The root and its children have a prefix, and the relationships another
    // than `r`.
    let root = |body: &str| {
        format!(
            r#"<x:worksheet xmlns:x="{NS}" xmlns:q="urn:q" xmlns:rel="{R}">{body}</x:worksheet>"#
        )
    };
    assert_eq!(
        text(&root("<x:sheetData/>"), add),
        root(
            r#"<x:sheetData/><x:tableParts count="1"><x:tablePart rel:id="rId7"/></x:tableParts>"#
        )
    );
    assert_eq!(
        text(
            &root(
                r#"<x:sheetData/><x:tableParts count="1"><x:tablePart rel:id="rId1"/></x:tableParts>"#
            ),
            add
        ),
        root(
            r#"<x:sheetData/><x:tableParts count="2"><x:tablePart rel:id="rId1"/><x:tablePart rel:id="rId7"/></x:tableParts>"#
        )
    );
    // A `tableParts` with a prefix of its own.
    let own = |parts: &str| sheet(&format!("<sheetData/>{parts}"));
    assert_eq!(
        text(&own(&format!(r#"<m:tableParts xmlns:m="{NS}"/>"#)), add),
        own(&format!(
            r#"<m:tableParts xmlns:m="{NS}" count="1"><m:tablePart xmlns:r="{R}" r:id="rId7"/></m:tableParts>"#
        ))
    );
}

#[test]
fn a_table_part_declares_the_relationships_when_the_root_does_not() {
    let declared = |namespace: &str| {
        format!(
            r#"<tableParts count="1"><tablePart xmlns:r="{namespace}" r:id="rId7"/></tableParts>"#
        )
    };
    let xml = |root: &str, parts: &str| rooted(root, &format!("<sheetData/>{parts}"));
    let transitional = format!(r#"xmlns="{NS}""#);
    // The namespace of the other flavor is not the one of the part.
    let mixed = format!(r#"xmlns="{STRICT}" xmlns:r="{R}""#);
    for (root, namespace) in [(&transitional, R), (&mixed, STRICT_R)] {
        assert_eq!(
            text(&xml(root, ""), add),
            xml(root, &declared(namespace)),
            "{root}"
        );
    }
    let strict = format!(r#"xmlns="{STRICT}" xmlns:r="{STRICT_R}""#);
    assert_eq!(
        text(&xml(&strict, ""), add),
        xml(
            &strict,
            r#"<tableParts count="1"><tablePart r:id="rId7"/></tableParts>"#
        )
    );
    // The `tableParts` gives the prefix of the root another namespace.
    let root = format!(r#"xmlns="{NS}" xmlns:r="{R}""#);
    assert_eq!(
        text(&xml(&root, r#"<tableParts xmlns:r="urn:other"/>"#), add),
        xml(
            &root,
            &format!(
                r#"<tableParts xmlns:r="urn:other" count="1"><tablePart xmlns:r="{R}" r:id="rId7"/></tableParts>"#
            )
        )
    );
}

#[test]
fn a_filter_or_merged_ranges_in_a_wrapper_refuse_a_part_that_a_table_is_added_to() {
    let filter = r#"<autoFilter ref="A1:B2"/>"#;
    let merges = r#"<mergeCells count="1"><mergeCell ref="A1:B2"/></mergeCells>"#;
    let deep =
        format!("<customSheetViews><customSheetView>{filter}</customSheetView></customSheetViews>");
    let wrapped = |choice: &str, fallback: &str| {
        sheet(&format!(
            r#"<sheetData/><mc:AlternateContent {MC}><mc:Choice Requires="x14">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
        ))
    };
    for (choice, fallback, kind) in [
        (filter, "", "autoFilter"),
        ("<sheetCalcPr/>", filter, "autoFilter"),
        (merges, "", "mergeCells"),
        ("<sheetCalcPr/>", merges, "mergeCells"),
        // The first of the part is the one named.
        (merges, filter, "mergeCells"),
        (filter, "<tableParts/>", "autoFilter"),
    ] {
        let xml = wrapped(choice, fallback);
        let offset = xml.find("<mc:AlternateContent").unwrap();
        assert_eq!(
            refusal(&xml, add),
            format!(
                "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {kind}) {SHEET}"
            )
        );
        // An edit that adds no table writes them as they were.
        let output = text(&xml, |edit| {
            edit.set_row_height(1, Some(20.0)).unwrap();
        });
        assert!(output.contains(&xml[offset..]), "{output}");
    }
    // The filter of a custom view is not the one of the sheet.
    let xml = wrapped(&deep, "");
    assert!(text(&xml, add).contains(r#"<tableParts count="1">"#));
}

#[test]
fn table_parts_that_are_late_repeated_or_wrapped_are_refused() {
    let wrapped = |content: &str| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14"><sheetCalcPr/></mc:Choice><mc:Fallback><sheetCalcPr/>{content}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    for (body, found) in [
        (
            "<sheetData/><extLst/><tableParts/>".to_owned(),
            "<tableParts",
        ),
        (
            r#"<sheetData/><tableParts/><tableParts count="0"/>"#.to_owned(),
            "<tableParts count",
        ),
        (
            format!("<sheetData/>{}", wrapped("<tableParts/>")),
            "<mc:AlternateContent",
        ),
        (
            format!("<sheetData/>{}<tableParts/>", wrapped("<tableParts/>")),
            "<mc:AlternateContent",
        ),
    ] {
        let xml = sheet(&body);
        let offset = xml.find(found).unwrap();
        assert_eq!(
            refusal(&xml, add),
            format!(
                "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: tableParts) {SHEET}"
            )
        );
        // An edit that adds no table writes them as they were.
        let output = run(&xml, |edit| edit.merge(super::r("A1:B2")).unwrap());
        let merged = r#"<mergeCells count="1"><mergeCell ref="A1:B2"/></mergeCells>"#;
        assert_eq!(output.sheet().replace(merged, ""), xml);
        let copied = run(&xml, |_| {});
        assert!(copied.holds(&xml));
    }
}
