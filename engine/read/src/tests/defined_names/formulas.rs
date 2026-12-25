//! The formula of a defined name: its pieces of text joined, its escapes
//! undone, its length held to the limit, and none for one with an element
//! inside it.

use super::{DefinedName, FormulaText, NS, R, names, package, plain, read_with};

/// A name `name` of the workbook whose `formula` is `None`.
fn without_formula(name: &str) -> DefinedName {
    DefinedName {
        formula: None,
        ..plain(name, "")
    }
}

/// A name of the workbook whose formula is longer than the limit.
fn too_long(name: &str) -> DefinedName {
    DefinedName {
        formula: Some(FormulaText::TooLong),
        ..plain(name, "")
    }
}

#[test]
fn an_element_inside_a_definedname_leaves_no_formula() {
    let body = concat!(
        "<definedNames>",
        r#"<definedName name="a">1<x/>2</definedName>"#,
        r#"<definedName name="b"><x><y>1</y></x></definedName>"#,
        r#"<definedName name="c">3</definedName>"#,
        "</definedNames>",
    );
    assert_eq!(
        names(body),
        vec![without_formula("a"), without_formula("b"), plain("c", "3")]
    );
}

#[test]
fn an_empty_formula_and_an_empty_element_are_passed() {
    let body = concat!(
        "<definedNames>\n",
        r#"<definedName name="a"></definedName>"#,
        "<![CDATA[outside]]>\n",
        r#"<definedName name="b" hidden="1"/>"#,
        "&amp;",
        "</definedNames>",
    );
    let hidden = DefinedName {
        hidden: true,
        ..plain("b", "")
    };
    assert_eq!(names(body), vec![plain("a", ""), hidden]);
}

#[test]
fn text_cdata_and_references_make_one_formula() {
    let body = concat!(
        "<definedNames>",
        r#"<definedName name="a">"x&amp;"&#38;<![CDATA[A1<B1]]>&#x41;<!-- c -->&lt;2</definedName>"#,
        "</definedNames>",
    );
    assert_eq!(names(body), vec![plain("a", "\"x&\"&A1<B1A<2")]);
}

#[test]
fn the_escapes_of_a_name_and_a_formula_are_undone() {
    let body = concat!(
        "<definedNames>",
        r#"<definedName name="_x0041__x005F_x0042_">"_x0043_"</definedName>"#,
        r#"<definedName name="_x00&#52;4_">_x00<![CDATA[45]]>_&#95;x0046&#95;</definedName>"#,
        "</definedNames>",
    );
    assert_eq!(
        names(body),
        vec![plain("A_x0042_", "\"C\""), plain("D", "EF")]
    );
}

#[test]
fn a_formula_longer_than_the_limit_in_bytes_as_written_is_too_long() {
    let body = concat!(
        "<definedNames>",
        r#"<definedName name="exact">1234567</definedName>"#,
        r#"<definedName name="over">12345678</definedName>"#,
        r#"<definedName name="pieces">12<![CDATA[3456]]>78</definedName>"#,
        r#"<definedName name="after">12345678<![CDATA[9]]>&amp;</definedName>"#,
        r#"<definedName name="wide">ああa</definedName>"#,
        r#"<definedName name="wider">ああab</definedName>"#,
        r#"<definedName name="escape">_x0041_</definedName>"#,
        r#"<definedName name="escaped">_x0041_b</definedName>"#,
        "</definedNames>",
    );
    let (read, names, seen) = read_with(package(NS, R, body), 7);
    assert_eq!(
        (read, names, seen),
        (
            true,
            vec![
                plain("exact", "1234567"),
                too_long("over"),
                too_long("pieces"),
                too_long("after"),
                plain("wide", "ああa"),
                too_long("wider"),
                plain("escape", "A"),
                too_long("escaped"),
            ],
            vec![]
        )
    );
}
