//! `set_legacy_drawing`: where the `legacyDrawing` is written, the prefix its
//! `r:id` has, and what is refused.

use super::wrapped::MC;
use super::{NS, R, STRICT_NS as STRICT, refusal, sheet, text};
use crate::sheet::SheetEdit;

fn set(edit: &mut SheetEdit) {
    edit.set_legacy_drawing("rId7".to_owned());
}

/// A worksheet whose root has the attributes `root`.
fn rooted(root: &str, body: &str) -> String {
    format!("<worksheet {root}>{body}</worksheet>")
}

#[test]
fn it_is_written_where_the_schema_puts_it() {
    let root = format!(r#"xmlns="{NS}" xmlns:r="{R}""#);
    let xml = |drawing: &str| {
        let after = r#"<legacyDrawingHF r:id="rId2"/><tableParts count="0"/>"#;
        rooted(
            &root,
            &format!(r#"<sheetData/><drawing r:id="rId1"/>{drawing}{after}"#),
        )
    };
    let new = r#"<legacyDrawing r:id="rId7"/>"#;
    assert_eq!(text(&xml(""), set), xml(new));
    // It takes the place of the one the part has.
    let old = r#"<legacyDrawing r:id="rId3"></legacyDrawing>"#;
    assert_eq!(text(&xml(old), set), xml(new));
}

#[test]
fn it_takes_the_prefixes_of_the_part_or_declares_one() {
    assert_eq!(
        text(&sheet("<sheetData/>"), set),
        sheet(&format!(
            r#"<sheetData/><legacyDrawing xmlns:r="{R}" r:id="rId7"/>"#
        ))
    );
    let prefixed = |drawing: &str| {
        format!(r#"<r:worksheet xmlns:r="{NS}"><r:sheetData/>{drawing}</r:worksheet>"#)
    };
    assert_eq!(
        text(&prefixed(""), set),
        prefixed(&format!(
            r#"<r:legacyDrawing xmlns:rel="{R}" rel:id="rId7"/>"#
        ))
    );
    let strict_r = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    let strict = |drawing: &str| {
        let root = format!(r#"xmlns="{STRICT}" xmlns:q="{strict_r}""#);
        rooted(&root, &format!("<sheetData/>{drawing}"))
    };
    assert_eq!(
        text(&strict(""), set),
        strict(r#"<legacyDrawing q:id="rId7"/>"#)
    );
}

#[test]
fn a_part_that_keeps_one_in_an_alternate_content_is_refused() {
    let wrapped = format!(
        r#"<sheetData/><mc:AlternateContent {MC}><mc:Choice Requires="x14"><legacyDrawing/></mc:Choice></mc:AlternateContent>"#
    );
    assert!(refusal(&sheet(&wrapped), set).contains("legacyDrawing"));
}
