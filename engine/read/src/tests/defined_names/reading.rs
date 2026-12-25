//! Which `definedName` elements are passed, in what order, and with what
//! name, scope, formula and `hidden`.

use super::{
    DefinedName, FormulaText, Item, NS, NameScope, R, STRICT_NS, STRICT_R, names, package, plain,
    read_with,
};

#[test]
fn names_come_in_the_order_of_the_file_with_scope_and_hidden() {
    let body = concat!(
        "<definedNames>",
        r#"<definedName name="b">S!$A$1</definedName>"#,
        r#"<definedName name="a" localSheetId="0" hidden="1">1+1</definedName>"#,
        r#"<definedName name="c" localSheetId="7" comment="x">"y"</definedName>"#,
        "</definedNames>",
    );
    assert_eq!(
        names(body),
        vec![
            plain("b", "S!$A$1"),
            DefinedName {
                name: "a".to_owned(),
                scope: NameScope::Sheet(0),
                formula: Some(FormulaText::Whole("1+1".to_owned())),
                hidden: true,
            },
            DefinedName {
                name: "c".to_owned(),
                scope: NameScope::Sheet(7),
                formula: Some(FormulaText::Whole("\"y\"".to_owned())),
                hidden: false,
            },
        ]
    );
}

/// A name of the workbook with no `localSheetId`, whose `hidden` is
/// `hidden`.
fn with_hidden(name: &str, hidden: bool) -> DefinedName {
    DefinedName {
        hidden,
        ..plain(name, "1")
    }
}

#[test]
fn hidden_is_true_only_for_a_true_xsd_boolean() {
    let body = concat!(
        "<definedNames>",
        r#"<definedName name="a" hidden="1">1</definedName>"#,
        r#"<definedName name="b" hidden=" true ">1</definedName>"#,
        r#"<definedName name="c" hidden="0">1</definedName>"#,
        r#"<definedName name="d" hidden="false">1</definedName>"#,
        r#"<definedName name="e">1</definedName>"#,
        r#"<definedName name="f" hidden="TRUE">1</definedName>"#,
        r#"<definedName name="g" hidden="yes">1</definedName>"#,
        r#"<definedName name="h" hidden="">1</definedName>"#,
        "</definedNames>",
    );
    assert_eq!(
        names(body),
        vec![
            with_hidden("a", true),
            with_hidden("b", true),
            with_hidden("c", false),
            with_hidden("d", false),
            with_hidden("e", false),
            with_hidden("f", false),
            with_hidden("g", false),
            with_hidden("h", false),
        ]
    );
}

#[test]
fn a_local_sheet_id_that_is_no_unsigned_int_is_unreadable() {
    let ids = [
        "0",
        " 2\t",
        "4294967295",
        "4294967296",
        "-1",
        "a",
        "1.5",
        "",
        " ",
    ];
    let body: String = (ids.iter())
        .map(|id| format!(r#"<definedName name="n" localSheetId="{id}">1</definedName>"#))
        .collect();
    let scoped = |scope| DefinedName {
        scope,
        ..plain("n", "1")
    };
    assert_eq!(
        names(&format!("<definedNames>{body}</definedNames>")),
        vec![
            scoped(NameScope::Sheet(0)),
            scoped(NameScope::Sheet(2)),
            scoped(NameScope::Sheet(u32::MAX)),
            scoped(NameScope::Unreadable),
            scoped(NameScope::Unreadable),
            scoped(NameScope::Unreadable),
            scoped(NameScope::Unreadable),
            scoped(NameScope::Unreadable),
            scoped(NameScope::Unreadable),
        ]
    );
}

#[test]
fn a_name_is_empty_when_left_out_and_keeps_its_spaces_when_given() {
    let body = concat!(
        "<definedNames>",
        "<definedName>1</definedName>",
        r#"<definedName name=" a "> 2 </definedName>"#,
        "</definedNames>",
    );
    assert_eq!(names(body), vec![plain("", "1"), plain(" a ", " 2 ")]);
}

#[test]
fn a_strict_workbook_is_read_as_a_transitional_one() {
    let body = r#"<definedNames><definedName name="a">1</definedName></definedNames>"#;
    let (read, names, seen) = read_with(package(STRICT_NS, STRICT_R, body), 100);
    assert_eq!((read, names, seen), (true, vec![plain("a", "1")], vec![]));
}

#[test]
fn only_the_definednames_of_the_workbook_in_its_namespace_name_anything() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let elsewhere =
        r#"<definedNames><definedName name="no">1</definedName></definedNames>"#.to_owned();
    let body = format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="{mc}"><mc:Choice Requires="o">{elsewhere}</mc:Choice></mc:AlternateContent>"#,
            r#"<definedNames>"#,
            r#"<definedName name="yes">1</definedName>"#,
            r#"<x><definedName name="grandchild">1</definedName></x>"#,
            r#"<o:definedName xmlns:o="urn:o" name="other">1</o:definedName>"#,
            r#"<definedName xmlns="{strict}" name="strict">1</definedName>"#,
            r#"</definedNames>"#,
            r#"<extLst><ext uri="u">{elsewhere}</ext></extLst>"#,
        ),
        mc = mc,
        strict = STRICT_NS,
        elsewhere = elsewhere,
    );
    assert_eq!(names(&body), vec![plain("yes", "1")]);
}

#[test]
fn definednames_of_another_namespace_name_nothing() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let xml = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}" xmlns:mc="{mc}" xmlns:o="urn:o" mc:Ignorable="o"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets><o:definedNames><definedName name="no">1</definedName></o:definedNames></workbook>"#
    );
    let mut items = package(NS, R, "");
    items[2] = Item::stored("xl/workbook.xml", xml.as_bytes());
    assert_eq!(read_with(items, 100), (true, vec![], vec![]));
}

#[test]
fn a_workbook_without_definednames_has_no_names() {
    assert_eq!(names(""), vec![]);
    assert_eq!(names("<definedNames/>"), vec![]);
}
