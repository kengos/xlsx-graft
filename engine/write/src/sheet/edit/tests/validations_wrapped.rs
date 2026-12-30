//! An `mc:AlternateContent` in or beside a list of data validations that is
//! written again, and the namespace prefix of the rules added to a list.

use super::validations::{add, plain};
use super::validations_x14::{X14, XM, decl, ext, item, list};
use super::wrapped::MC;
use super::{NS, SHEET, r, refusal, run, sheet, text};
use crate::sheet::SheetEdit;

/// An `mc:AlternateContent` whose `mc:Choice` holds `content`.
fn wrapper(content: &str) -> String {
    format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{content}</mc:Choice><mc:Fallback/></mc:AlternateContent>"#
    )
}

/// The refusal of `name` at the last `mc:AlternateContent` of `xml`.
fn expected(xml: &str, name: &str) -> String {
    let offset = xml.rfind("<mc:AlternateContent").unwrap();
    format!(
        "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
    )
}

fn remove_a1(edit: &mut SheetEdit) {
    edit.remove_data_validations(r("A1")).unwrap();
}

fn add_c1(edit: &mut SheetEdit) {
    add(edit, "C1", "1").unwrap();
}

fn add_extension_c1(edit: &mut SheetEdit) {
    add(edit, "C1", "S!A1").unwrap();
}

#[test]
fn a_list_of_the_sheet_that_holds_alternate_content_is_refused_when_it_is_written_again() {
    let wrapped = wrapper(&plain("B1", "1"));
    for items in [
        format!("{}{wrapped}", plain("A1", "1")),
        format!(r#"{}<mc:AlternateContent {MC}/>"#, plain("A1", "1")),
    ] {
        let xml = sheet(&format!(
            r#"<sheetData/><dataValidations count="2">{items}</dataValidations>"#
        ));
        for call in [remove_a1, add_c1] {
            assert_eq!(
                refusal(&xml, call),
                expected(&xml, "dataValidations"),
                "{items}"
            );
        }
        // A rule of the other list does not write this one again.
        let got = text(&xml, add_extension_c1);
        let added = format!("<extLst>{}</extLst>", ext(&list(1, &item("C1", "S!A1"))));
        assert_eq!(
            got,
            xml.replace("</worksheet>", &format!("{added}</worksheet>")),
            "{items}"
        );
    }
}

#[test]
fn an_x14_list_that_holds_alternate_content_is_refused_when_it_is_written_again() {
    let wrapped = wrapper(&item("B1", "S!A1"));
    let items = format!("{}{wrapped}", item("A1", "S!A1"));
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(2, &items))
    ));
    for call in [remove_a1, add_extension_c1] {
        assert_eq!(refusal(&xml, call), expected(&xml, "dataValidations"));
    }
    let got = text(&xml, add_c1);
    let added = format!(
        r#"<sheetData/><dataValidations count="1">{}</dataValidations>"#,
        plain("C1", "1")
    );
    assert_eq!(got, xml.replace("<sheetData/>", &added));
}

#[test]
fn alternate_content_inside_a_rule_is_written_as_it_was() {
    let values = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x12ac" xmlns:x12ac="urn:x12ac"><x12ac:list>a,b</x12ac:list></mc:Choice><mc:Fallback><formula1>"a,b"</formula1></mc:Fallback></mc:AlternateContent>"#
    );
    let kept = format!(r#"<dataValidation type="list" sqref="B1">{values}</dataValidation>"#);
    let xml = sheet(&format!(
        r#"<sheetData/><dataValidations count="2">{}{kept}</dataValidations>"#,
        plain("A1", "1")
    ));
    let got = text(&xml, |edit| {
        remove_a1(edit);
        add_c1(edit);
    });
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="2">{kept}{}</dataValidations>"#,
        plain("C1", "1")
    ));
    assert_eq!(got, expected);
    let kept = format!("<x14:dataValidation>{values}<xm:sqref>B1</xm:sqref></x14:dataValidation>");
    let items = format!("{}{kept}", item("A1", "S!A1"));
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(2, &items))
    ));
    let got = text(&xml, remove_a1);
    let expected = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(1, &kept))
    ));
    assert_eq!(got, expected);
}

#[test]
fn an_ext_whose_alternate_content_holds_a_list_is_refused_when_it_is_written_again() {
    let wrapped = wrapper(&list(1, &item("B1", "S!A1")));
    let direct = list(1, &item("A1", "S!A1"));
    // With no list of its own, the `ext` would get a second one.
    let alone = sheet(&format!("<sheetData/><extLst>{}</extLst>", ext(&wrapped)));
    let got = refusal(&alone, add_extension_c1);
    assert_eq!(got, expected(&alone, "dataValidations"));
    for body in [format!("{direct}{wrapped}"), format!("{wrapped}{direct}")] {
        let xml = sheet(&format!("<sheetData/><extLst>{}</extLst>", ext(&body)));
        for call in [remove_a1, add_extension_c1] {
            assert_eq!(
                refusal(&xml, call),
                expected(&xml, "dataValidations"),
                "{body}"
            );
        }
    }
}

#[test]
fn an_extlst_whose_alternate_content_holds_an_ext_of_the_data_validations_is_refused_when_it_is_written_again()
 {
    let wrapped = wrapper(&ext(&list(1, &item("B1", "S!A1"))));
    let direct = ext(&list(1, &item("A1", "S!A1")));
    for (body, call) in [
        (wrapped.clone(), add_extension_c1 as fn(&mut SheetEdit)),
        (format!("{direct}{wrapped}"), remove_a1),
        (format!("{wrapped}{direct}"), add_extension_c1),
    ] {
        let xml = sheet(&format!("<sheetData/><extLst>{body}</extLst>"));
        assert_eq!(refusal(&xml, call), expected(&xml, "ext"), "{body}");
    }
}

#[test]
fn alternate_content_that_holds_no_list_of_data_validations_is_written_as_it_was() {
    // A list of another namespace, and an `ext` of another kind.
    let other = wrapper(r#"<o:dataValidations xmlns:o="urn:o"/><ext uri="{other}"><a/></ext>"#);
    let lone = format!(r#"<mc:AlternateContent {MC}/>"#);
    let body = format!("{other}{lone}");
    let xml = sheet(&format!(
        "<sheetData/><extLst>{body}{}</extLst>",
        ext(&body)
    ));
    let got = text(&xml, add_extension_c1);
    let added = format!(
        r#"<x14:dataValidations{} count="1">{}</x14:dataValidations>"#,
        decl(),
        item("C1", "S!A1")
    );
    let expected = sheet(&format!(
        "<sheetData/><extLst>{body}{}</extLst>",
        ext(&format!("{body}{added}"))
    ));
    assert_eq!(got, expected);
    assert!(run(&xml, |_| {}).holds(&xml));
}

#[test]
fn a_list_inside_an_element_of_the_ext_that_is_not_alternate_content_is_kept() {
    let other = format!("<other>{}</other>", list(1, &item("B1", "S!A1")));
    let xml = sheet(&format!("<sheetData/><extLst>{}</extLst>", ext(&other)));
    let got = text(&xml, add_extension_c1);
    let added = format!(
        r#"<x14:dataValidations{} count="1">{}</x14:dataValidations>"#,
        decl(),
        item("C1", "S!A1")
    );
    let expected = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&format!("{other}{added}"))
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_rule_added_to_a_list_takes_the_prefix_of_the_list() {
    let start = format!(r#"<s:dataValidations xmlns:s="{NS}" xmlns="urn:other""#);
    for part in [
        format!(r#"{start} count="0"/>"#),
        format!(r#"{start} count="0"></s:dataValidations>"#),
    ] {
        let got = text(&sheet(&format!("<sheetData/>{part}")), add_c1);
        let expected = sheet(&format!(
            r#"<sheetData/>{start} count="1"><s:dataValidation type="custom" sqref="C1"><s:formula1>1</s:formula1></s:dataValidation></s:dataValidations>"#
        ));
        assert_eq!(got, expected, "{part}");
    }
    // A list with no prefix of a root that has one.
    let xml = format!(
        r#"<s:worksheet xmlns:s="{NS}" xmlns:x14="{X14}" xmlns:xm="{XM}"><s:sheetData/><dataValidations xmlns="{NS}"/></s:worksheet>"#
    );
    let got = text(&xml, add_c1);
    let added = format!(
        r#"<dataValidations xmlns="{NS}" count="1">{}</dataValidations>"#,
        plain("C1", "1")
    );
    let expected = xml.replace(&format!(r#"<dataValidations xmlns="{NS}"/>"#), &added);
    assert_eq!(got, expected);
}
