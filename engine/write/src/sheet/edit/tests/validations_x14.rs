//! `add_data_validation` for rules of the x14 extension: the `extLst`, the
//! `ext` of the data validations and its list, and the namespaces declared
//! around the rules.

use super::validations::{add, plain};
use super::{NS, refusal, sheet, text};
use crate::sheet::SheetEdit;

pub(super) const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
pub(super) const XM: &str = "http://schemas.microsoft.com/office/excel/2006/main";
pub(super) const URI: &str = "{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}";

/// The declarations of `x14` and `xm`.
pub(super) fn decl() -> String {
    format!(r#" xmlns:x14="{X14}" xmlns:xm="{XM}""#)
}

/// The `x14:dataValidation` of the rule of `formula` (`S!A1`) over `cells`,
/// with `declarations` on the element.
pub(super) fn item_with(cells: &str, formula: &str, declarations: &str) -> String {
    format!(
        r#"<x14:dataValidation{declarations} type="custom"><x14:formula1><xm:f>{formula}</xm:f></x14:formula1><xm:sqref>{cells}</xm:sqref></x14:dataValidation>"#
    )
}

/// [`item_with`] with no declaration.
pub(super) fn item(cells: &str, formula: &str) -> String {
    item_with(cells, formula, "")
}

/// The `ext` of the data validations around `body`, as written new.
pub(super) fn ext(body: &str) -> String {
    format!(r#"<ext uri="{URI}"{}>{body}</ext>"#, decl())
}

/// The list of `items`, `count` of them, as written in an `ext` that declares
/// the prefixes.
pub(super) fn list(count: usize, items: &str) -> String {
    format!(r#"<x14:dataValidations count="{count}">{items}</x14:dataValidations>"#)
}

fn one(edit: &mut SheetEdit) {
    add(edit, "A1", "S!A1").unwrap();
}

#[test]
fn a_part_with_no_extlst_gets_one_at_the_end() {
    let got = text(&sheet("<sheetData/><pageMargins/>"), one);
    let expected = sheet(&format!(
        "<sheetData/><pageMargins/><extLst>{}</extLst>",
        ext(&list(1, &item("A1", "S!A1")))
    ));
    assert_eq!(got, expected);
}

#[test]
fn an_empty_extlst_is_filled() {
    for empty in ["<extLst/>", "<extLst></extLst>"] {
        let got = text(&sheet(&format!("<sheetData/>{empty}")), one);
        let expected = sheet(&format!(
            "<sheetData/><extLst>{}</extLst>",
            ext(&list(1, &item("A1", "S!A1")))
        ));
        assert_eq!(got, expected, "{empty}");
    }
}

#[test]
fn an_extlst_with_another_ext_gets_the_new_ext_after_it() {
    let other = r#"<ext uri="{other}"><a xmlns="urn:a"><dataValidations/></a></ext>"#;
    let got = text(
        &sheet(&format!("<sheetData/><extLst>{other}</extLst>")),
        one,
    );
    let expected = sheet(&format!(
        "<sheetData/><extLst>{other}{}</extLst>",
        ext(&list(1, &item("A1", "S!A1")))
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_prefixed_root_gives_its_prefix_to_the_extlst_and_the_ext() {
    let xml = format!(r#"<s:worksheet xmlns:s="{NS}"><s:sheetData/></s:worksheet>"#);
    let got = text(&xml, one);
    let expected = format!(
        r#"<s:worksheet xmlns:s="{NS}"><s:sheetData/><s:extLst><s:ext uri="{URI}"{}>{}</s:ext></s:extLst></s:worksheet>"#,
        decl(),
        list(1, &item("A1", "S!A1"))
    );
    assert_eq!(got, expected);
}

#[test]
fn a_rule_is_added_to_the_list_of_the_part_and_counted() {
    let old = item("C3", "S!C1");
    let lists = [
        ext(&format!(
            r#"<x14:dataValidations count="9" disablePrompts="1">{old}<!--c--></x14:dataValidations>"#
        )),
        // The declarations of the list, not of the `ext`.
        format!(
            r#"<ext uri="{URI}"><x14:dataValidations{} count="1">{old}</x14:dataValidations></ext>"#,
            decl()
        ),
    ];
    let expected = [
        ext(&format!(
            r#"<x14:dataValidations count="2" disablePrompts="1">{old}<!--c-->{}</x14:dataValidations>"#,
            item("A1", "S!A1")
        )),
        format!(
            r#"<ext uri="{URI}"><x14:dataValidations{} count="2">{old}{}</x14:dataValidations></ext>"#,
            decl(),
            item("A1", "S!A1")
        ),
    ];
    for (part, expected) in lists.iter().zip(&expected) {
        let got = text(&sheet(&format!("<sheetData/><extLst>{part}</extLst>")), one);
        assert_eq!(
            got,
            sheet(&format!("<sheetData/><extLst>{expected}</extLst>"))
        );
    }
}

#[test]
fn an_empty_list_of_the_part_is_filled() {
    for empty in [
        "<x14:dataValidations/>",
        r#"<x14:dataValidations count="0"></x14:dataValidations>"#,
    ] {
        let got = text(
            &sheet(&format!("<sheetData/><extLst>{}</extLst>", ext(empty))),
            one,
        );
        let expected = sheet(&format!(
            "<sheetData/><extLst>{}</extLst>",
            ext(&list(1, &item("A1", "S!A1")))
        ));
        assert_eq!(got, expected, "{empty}");
    }
}

#[test]
fn an_ext_with_no_list_gets_one_with_the_declarations() {
    let start = format!(r#"<ext uri="{URI}">"#);
    let new_list = format!(
        r#"<x14:dataValidations{} count="1">{}</x14:dataValidations>"#,
        decl(),
        item("A1", "S!A1")
    );
    for (part, expected) in [
        (
            format!("{start}<other/></ext>"),
            format!("{start}<other/>{new_list}</ext>"),
        ),
        (format!("{start}</ext>"), format!("{start}{new_list}</ext>")),
        (
            format!(r#"<ext uri="{URI}"/>"#),
            format!("{start}{new_list}</ext>"),
        ),
    ] {
        let got = text(&sheet(&format!("<sheetData/><extLst>{part}</extLst>")), one);
        assert_eq!(
            got,
            sheet(&format!("<sheetData/><extLst>{expected}</extLst>")),
            "{part}"
        );
    }
}

#[test]
fn an_item_declares_the_prefixes_a_list_does_not_bind_to_their_namespaces() {
    let lists = [
        // `xm` is not declared.
        format!(r#"xmlns:x14="{X14}""#),
        // `xm` is bound to another namespace.
        format!(r#"xmlns:x14="{X14}" xmlns:xm="urn:other""#),
        // The namespaces have other prefixes.
        format!(r#"xmlns:a="{X14}" xmlns:m="{XM}""#),
    ];
    for declared in lists {
        let prefix = if declared.contains("xmlns:a=") {
            "a"
        } else {
            "x14"
        };
        let part = format!(
            r#"<ext uri="{URI}" {declared}><{prefix}:dataValidations count="0"></{prefix}:dataValidations></ext>"#
        );
        let got = text(&sheet(&format!("<sheetData/><extLst>{part}</extLst>")), one);
        let expected = format!(
            r#"<ext uri="{URI}" {declared}><{prefix}:dataValidations count="1">{}</{prefix}:dataValidations></ext>"#,
            item_with("A1", "S!A1", &decl())
        );
        assert_eq!(
            got,
            sheet(&format!("<sheetData/><extLst>{expected}</extLst>")),
            "{declared}"
        );
    }
}

#[test]
fn a_rule_of_each_form_is_written_to_its_list() {
    let got = text(&sheet("<sheetData/>"), |edit| {
        add(edit, "A1", "S!A1").unwrap();
        add(edit, "B1", "1").unwrap();
        add(edit, "C1", "S!A2").unwrap();
    });
    let items = [item("A1", "S!A1"), item("C1", "S!A2")].concat();
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="1">{}</dataValidations><extLst>{}</extLst>"#,
        plain("B1", "1"),
        ext(&list(2, &items))
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_second_ext_of_the_data_validations_or_a_second_list_is_refused() {
    let old = list(1, &item("C3", "S!C1"));
    let exts = sheet(&format!("<sheetData/><extLst>{0}{0}</extLst>", ext(&old)));
    let lists = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&format!("{old}{old}"))
    ));
    for (xml, at, name) in [
        (exts, "<ext ", "ext"),
        (lists, "<x14:dataValidations", "dataValidations"),
    ] {
        let offset = xml.rfind(at).unwrap();
        let expected = format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {}",
            super::SHEET
        );
        assert_eq!(refusal(&xml, one), expected, "{name}");
        // A rule of the other form does not rewrite the `extLst`.
        let got = text(&xml, |edit| add(edit, "A1", "1").unwrap());
        let added = format!(
            r#"<sheetData/><dataValidations count="1">{}</dataValidations><extLst>"#,
            plain("A1", "1")
        );
        assert_eq!(got, xml.replace("<sheetData/><extLst>", &added), "{name}");
    }
}

#[test]
fn a_second_extlst_is_refused() {
    let xml = sheet("<sheetData/><extLst/><extLst/>");
    let offset = xml.rfind("<extLst").unwrap();
    let expected = format!(
        "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: extLst) {}",
        super::SHEET
    );
    assert_eq!(refusal(&xml, one), expected);
}

#[test]
fn text_comments_and_other_elements_of_the_extlst_and_the_ext_are_written_as_they_were() {
    let other = r#"<ext uri="{other}"/>"#;
    let old = item("C3", "S!C1");
    let body = format!(
        "\n  <other/>\n  <other><a/></other><!--c-->{}<!--d-->",
        list(1, &old)
    );
    let part = format!(
        "<sheetData/><extLst>\n {other}<!--e-->{}\n</extLst>",
        ext(&body)
    );
    let got = text(&sheet(&part), one);
    let body = format!(
        "\n  <other/>\n  <other><a/></other><!--c-->{}<!--d-->",
        list(2, &format!("{old}{}", item("A1", "S!A1")))
    );
    let expected = format!(
        "<sheetData/><extLst>\n {other}<!--e-->{}\n</extLst>",
        ext(&body)
    );
    assert_eq!(got, sheet(&expected));
}

/// Removes every rule of the columns A to Z and the rows 1 to 99.
fn remove_all(edit: &mut SheetEdit) {
    edit.remove_data_validations(super::r("A1:Z99")).unwrap();
}

#[test]
fn a_second_list_or_ext_is_refused_when_every_rule_of_the_lists_is_removed() {
    let old = list(1, &item("C3", "S!C1"));
    let second = list(1, &item("D4", "S!C1"));
    let other = r#"<ext uri="{other}"/>"#;
    let two_lists = ext(&format!("{old}{second}"));
    let empty = r#"<x14:dataValidations count="0"/>"#.to_owned();
    let with_empty = ext(&format!("{old}{empty}"));
    let cases = [
        // The `extLst` is left with nothing.
        (
            format!("<extLst>{two_lists}</extLst>"),
            &second,
            "dataValidations",
        ),
        // The `ext` is left with nothing, the `extLst` is not.
        (
            format!("<extLst>{other}{two_lists}</extLst>"),
            &second,
            "dataValidations",
        ),
        // The second list has no end tag.
        (
            format!("<extLst>{with_empty}</extLst>"),
            &empty,
            "dataValidations",
        ),
        (
            format!("<extLst>{}{}</extLst>", ext(&old), ext(&second)),
            &second,
            "ext",
        ),
    ];
    for (body, second, name) in cases {
        let xml = sheet(&format!("<sheetData/>{body}"));
        let element = if name == "ext" {
            ext(second)
        } else {
            second.clone()
        };
        let offset = xml.find(&element).unwrap();
        let expected = format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {}",
            super::SHEET
        );
        assert_eq!(refusal(&xml, remove_all), expected, "{body}");
    }
}

#[test]
fn comments_in_an_extlst_or_an_ext_left_out_are_not_written_with_it() {
    let inside = format!("<!--a-->{}<!--b-->", list(1, &item("C3", "S!C1")));
    let ours = ext(&inside);
    let other = r#"<ext uri="{other}"/>"#;
    let cases = [
        (
            format!("<extLst><!--c-->{ours}<!--d--></extLst>"),
            String::new(),
        ),
        (
            format!("<extLst>{ours}<!--c-->{other}</extLst>"),
            format!("<extLst><!--c-->{other}</extLst>"),
        ),
    ];
    for (body, left) in cases {
        let got = text(&sheet(&format!("<sheetData/>{body}")), remove_all);
        assert_eq!(got, sheet(&format!("<sheetData/>{left}")), "{body}");
    }
}
