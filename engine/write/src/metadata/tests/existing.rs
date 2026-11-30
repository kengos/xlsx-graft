//! `dynamic_array` on a metadata part the workbook has: one that holds the
//! XLDAPR type, its future metadata and a cell metadata `bk` is left as it is
//! (its compressed bytes are copied), and one that lacks the type, the future
//! metadata or the cell metadata is given it, with everything else of the
//! part as it was.

use super::{
    Book, MAIN, STRICT, STRICT_KIND, XDA, fixture, given, new_bk, new_cell, new_cell_bk,
    new_future, new_type, new_types, raw, run,
};

pub(super) const TYPE_X: &str = r#"<metadataType name="XLDAPR" minSupportedVersion="120000"/>"#;
pub(super) const TYPE_R: &str =
    r#"<metadataType name="XLRICHVALUE" minSupportedVersion="120000"/>"#;
pub(super) const BK_DA: &str = r#"<bk><extLst><ext uri="{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}"><xda:dynamicArrayProperties fDynamic="1" fCollapsed="0"/></ext></extLst></bk>"#;

/// A metadata part whose root has `body`.
pub(super) fn doc(body: &str) -> String {
    format!(r#"<metadata xmlns="{MAIN}" xmlns:xda="{XDA}">{body}</metadata>"#)
}

/// `futureMetadata` of XLDAPR with `bks`.
pub(super) fn future(bks: &str) -> String {
    format!(r#"<futureMetadata name="XLDAPR" count="1">{bks}</futureMetadata>"#)
}

#[test]
fn a_part_that_holds_all_three_is_not_written_again() {
    for name in ["dynamic-array.xlsx", "python-in-excel.xlsm"] {
        let bytes = fixture(name);
        let run = run(bytes.clone());
        assert_eq!(run.number.map(|number| number.get()), Some(1), "{name}");
        assert_eq!(
            raw(&run.bytes, "xl/metadata.xml"),
            raw(&bytes, "xl/metadata.xml"),
            "{name}"
        );
    }
}

#[test]
fn a_part_with_only_xlrichvalue_is_given_the_type_the_future_and_the_cell_before_value_metadata() {
    let before = super::entry(&fixture("formulas.xlsx"), "xl/metadata.xml").unwrap();
    let run = run(fixture("formulas.xlsx"));
    let after = before
        .replacen(
            r#"<metadataTypes count="1">"#,
            r#"<metadataTypes count="2">"#,
            1,
        )
        .replacen(
            "</metadataTypes>",
            &format!("{}</metadataTypes>", new_type("")),
            1,
        )
        .replacen(
            "<valueMetadata",
            &format!("{}{}<valueMetadata", new_future(""), new_cell("", 2, 0)),
            1,
        );
    assert_eq!(run.number.map(|number| number.get()), Some(1));
    assert_eq!(run.part("xl/metadata.xml").unwrap(), after);
}

#[test]
fn another_bk_in_the_cell_metadata_is_kept_and_the_added_bk_goes_after_it() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<cellMetadata count="1"><bk><rc t="1" v="5"/></bk></cellMetadata>"#,
        future(BK_DA)
    );
    let (number, part, _) = given(&doc(&body));
    let after = body.replacen(
        "</cellMetadata>",
        &format!("{}</cellMetadata>", new_cell_bk("", 1, 0)),
        1,
    );
    assert_eq!(number, 2);
    assert_eq!(
        part,
        doc(&after.replacen(
            r#"<cellMetadata count="1">"#,
            r#"<cellMetadata count="2">"#,
            1
        ))
    );
}

#[test]
fn a_count_that_is_missing_is_not_added_and_one_that_is_wrong_is_set_to_the_number_of_children() {
    let cells = |attribute: &str| {
        format!(
            r#"<metadataTypes>{TYPE_X}</metadataTypes>{}<cellMetadata{attribute}><bk><rc t="1" v="5"/></bk></cellMetadata>"#,
            future(BK_DA)
        )
    };
    let appended = new_cell_bk("", 1, 0);
    let (number, part, _) = given(&doc(&cells("")));
    assert_eq!(number, 2);
    assert_eq!(
        part,
        doc(&cells("").replacen("</cellMetadata>", &format!("{appended}</cellMetadata>"), 1))
    );
    let (number, part, _) = given(&doc(&cells(r#" count="7""#)));
    assert_eq!(number, 2);
    assert_eq!(
        part,
        doc(&cells(r#" count="2""#).replacen(
            "</cellMetadata>",
            &format!("{appended}</cellMetadata>"),
            1
        ))
    );
}

#[test]
fn the_position_of_the_type_is_the_t_a_cell_is_looked_for_with() {
    let types = format!(r#"<metadataTypes count="2">{TYPE_R}{TYPE_X}</metadataTypes>"#);
    let found = format!(
        r#"{types}{}<cellMetadata count="1"><bk><rc t="2" v="0"/></bk></cellMetadata>"#,
        future(BK_DA)
    );
    let (number, _, copied) = given(&doc(&found));
    assert_eq!((number, copied), (1, true));
    let absent = format!("{types}{}", future(BK_DA));
    let (number, part, _) = given(&doc(&absent));
    assert_eq!(number, 1);
    assert_eq!(part, doc(&format!("{absent}{}", new_cell("", 2, 0))));
}

#[test]
fn a_bk_that_is_collapsed_or_not_dynamic_is_not_used() {
    let usable = [
        r#"fDynamic="1""#,
        r#"fDynamic="true" fCollapsed="false""#,
        r#"fDynamic=" 1 " fCollapsed="0""#,
    ];
    for attributes in usable {
        let bk = format!(
            r#"<bk><extLst><ext uri="u"><xda:dynamicArrayProperties {attributes}/></ext></extLst></bk>"#
        );
        let body = format!(
            r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata>"#,
            future(&bk)
        );
        let (number, _, copied) = given(&doc(&body));
        assert_eq!((number, copied), (1, true), "{attributes}");
    }
    let unusable = [
        r#"fDynamic="1" fCollapsed="1""#,
        r#"fDynamic="1" fCollapsed="true""#,
        r#"fDynamic="0""#,
        r#"fCollapsed="0""#,
    ];
    for attributes in unusable {
        let bk = format!(
            r#"<bk><extLst><ext uri="u"><xda:dynamicArrayProperties {attributes}/></ext></extLst></bk>"#
        );
        let body = format!(
            r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata>"#,
            future(&bk)
        );
        let (number, part, _) = given(&doc(&body));
        let after = body
            .replacen(
                "</futureMetadata>",
                &format!("{}</futureMetadata>", new_bk("")),
                1,
            )
            .replacen(
                r#"<futureMetadata name="XLDAPR" count="1">"#,
                r#"<futureMetadata name="XLDAPR" count="2">"#,
                1,
            )
            .replacen(
                "</cellMetadata>",
                &format!("{}</cellMetadata>", new_cell_bk("", 1, 1)),
                1,
            )
            .replacen(
                r#"<cellMetadata count="1">"#,
                r#"<cellMetadata count="2">"#,
                1,
            );
        assert_eq!(number, 2, "{attributes}");
        assert_eq!(part, doc(&after), "{attributes}");
    }
}

#[test]
fn a_bk_that_is_not_one_rc_of_numbers_is_not_used() {
    let bks = [
        r#"<bk><rc t="1" v="0"/><rc t="1" v="0"/></bk>"#,
        r#"<bk><rc t="1" v="0"/><x/></bk>"#,
        r#"<bk><x t="1" v="0"/></bk>"#,
        r#"<bk><rc t="a" v="0"/></bk>"#,
        r#"<bk><rc t="1"/></bk>"#,
        "<bk/>",
    ];
    for bk in bks {
        let body = format!(
            r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<cellMetadata count="1">{bk}</cellMetadata>"#,
            future(BK_DA)
        );
        let (number, part, _) = given(&doc(&body));
        let after = body
            .replacen(
                "</cellMetadata>",
                &format!("{}</cellMetadata>", new_cell_bk("", 1, 0)),
                1,
            )
            .replacen(
                r#"<cellMetadata count="1">"#,
                r#"<cellMetadata count="2">"#,
                1,
            );
        assert_eq!(number, 2, "{bk}");
        assert_eq!(part, doc(&after), "{bk}");
    }
}

#[test]
fn v_is_the_position_of_the_bk_counting_from_0_and_an_empty_bk_counts() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<cellMetadata count="1"><bk><rc t="1" v="1"/></bk></cellMetadata>"#,
        future(&format!("<bk/>{BK_DA}"))
    );
    let (number, _, copied) = given(&doc(&body));
    assert_eq!((number, copied), (1, true));
}

#[test]
fn a_prefixed_root_gets_prefixed_elements() {
    let before = format!(
        r#"<x:metadata xmlns:x="{MAIN}"><x:metadataTypes count="1"><x:metadataType name="Z"/></x:metadataTypes><x:valueMetadata/></x:metadata>"#
    );
    let (number, part, _) = given(&before);
    let after = before
        .replacen(r#"count="1""#, r#"count="2""#, 1)
        .replacen(
            "</x:metadataTypes>",
            &format!("{}</x:metadataTypes>", new_type("x:")),
            1,
        )
        .replacen(
            "<x:valueMetadata/>",
            &format!(
                "{}{}<x:valueMetadata/>",
                new_future("x:"),
                new_cell("x:", 2, 0)
            ),
            1,
        );
    assert_eq!(number, 1);
    assert_eq!(part, after);
}

#[test]
fn an_empty_root_is_given_metadata_types_future_metadata_and_cell_metadata() {
    let expected = format!("{}{}{}", new_types(""), new_future(""), new_cell("", 1, 0));
    let (number, part, _) = given(&format!(r#"<metadata xmlns="{MAIN}"/>"#));
    assert_eq!(number, 1);
    assert_eq!(
        part,
        format!(r#"<metadata xmlns="{MAIN}">{expected}</metadata>"#)
    );
    let (_, part, _) = given(&format!("<metadata xmlns=\"{MAIN}\">\n</metadata>"));
    assert_eq!(
        part,
        format!("<metadata xmlns=\"{MAIN}\">\n{expected}</metadata>")
    );
}

#[test]
fn an_empty_prefixed_root_is_opened_with_prefixed_elements() {
    let (_, part, _) = given(&format!(r#"<x:metadata xmlns:x="{MAIN}"/>"#));
    let expected = format!(
        "{}{}{}",
        new_types("x:"),
        new_future("x:"),
        new_cell("x:", 1, 0)
    );
    assert_eq!(
        part,
        format!(r#"<x:metadata xmlns:x="{MAIN}">{expected}</x:metadata>"#)
    );
}

#[test]
fn elements_with_no_content_are_opened_to_hold_the_added_items() {
    let body =
        r#"<metadataTypes count="0"/><futureMetadata name="XLDAPR" count="0"/><cellMetadata/>"#;
    let (number, part, _) = given(&doc(body));
    let expected = format!(
        r#"<metadataTypes count="1">{}</metadataTypes><futureMetadata name="XLDAPR" count="1">{}</futureMetadata><cellMetadata>{}</cellMetadata>"#,
        new_type(""),
        new_bk(""),
        new_cell_bk("", 1, 0)
    );
    assert_eq!(number, 1);
    assert_eq!(part, doc(&expected));
}

#[test]
fn the_future_and_the_cell_go_before_the_first_of_the_elements_that_follow_them() {
    let ext = format!(r#"<metadataTypes count="1">{TYPE_X}</metadataTypes><extLst/>"#);
    let (number, part, _) = given(&doc(&ext));
    assert_eq!(number, 1);
    let after = ext.replacen(
        "<extLst/>",
        &format!("{}{}<extLst/>", new_future(""), new_cell("", 1, 0)),
        1,
    );
    assert_eq!(part, doc(&after));
    let values = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<valueMetadata/><extLst/>"#,
        future(BK_DA)
    );
    let (_, part, _) = given(&doc(&values));
    let after = values.replacen(
        "<valueMetadata/>",
        &format!("{}<valueMetadata/>", new_cell("", 1, 0)),
        1,
    );
    assert_eq!(part, doc(&after));
}

#[test]
fn an_element_of_another_namespace_is_not_read() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes><o:futureMetadata xmlns:o="urn:o" name="XLDAPR"/>"#
    );
    let (number, part, _) = given(&doc(&body));
    assert_eq!(number, 1);
    assert_eq!(
        part,
        doc(&format!("{body}{}{}", new_future(""), new_cell("", 1, 0)))
    );
}

#[test]
fn only_the_first_cell_metadata_is_read() {
    let first = r#"<cellMetadata count="1"><bk><rc t="1" v="5"/></bk></cellMetadata>"#;
    let second = r#"<cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata>"#;
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}{first}{second}"#,
        future(BK_DA)
    );
    let (number, part, _) = given(&doc(&body));
    assert_eq!(number, 2);
    let after = body
        .replacen(
            "</cellMetadata>",
            &format!("{}</cellMetadata>", new_cell_bk("", 1, 0)),
            1,
        )
        .replacen(
            r#"<cellMetadata count="1">"#,
            r#"<cellMetadata count="2">"#,
            1,
        );
    assert_eq!(part, doc(&after));
}

#[test]
fn the_declaration_comments_and_whitespace_are_kept() {
    let before = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<!-- a --><metadata xmlns=\"{MAIN}\">\n  <metadataTypes count='1'>\n    {TYPE_R}\n  </metadataTypes>\n  <!-- b -->\n</metadata>\r\n"
    );
    let (number, part, _) = given(&before);
    let after = before
        .replacen("count='1'", r#"count="2""#, 1)
        .replacen(
            "</metadataTypes>",
            &format!("{}</metadataTypes>", new_type("")),
            1,
        )
        .replacen(
            "\n</metadata>",
            &format!("\n{}{}</metadata>", new_future(""), new_cell("", 2, 0)),
            1,
        );
    assert_eq!(number, 1);
    assert_eq!(part, after);
}

#[test]
fn a_strict_workbook_whose_part_is_strict_is_read_and_written_in_its_namespace() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}<cellMetadata count="1"><bk><rc t="1" v="5"/></bk></cellMetadata>"#,
        future(BK_DA)
    );
    let text = format!(r#"<metadata xmlns="{STRICT}" xmlns:xda="{XDA}">{body}</metadata>"#);
    let mut book = Book::with(&text);
    book.strict = true;
    book.rels = book.rels.replace(super::KIND, STRICT_KIND);
    let run = run(book.zip());
    let after = text
        .replacen(
            "</cellMetadata>",
            &format!("{}</cellMetadata>", new_cell_bk("", 1, 0)),
            1,
        )
        .replacen(
            r#"<cellMetadata count="1">"#,
            r#"<cellMetadata count="2">"#,
            1,
        );
    assert_eq!(run.number.map(|number| number.get()), Some(2));
    assert_eq!(run.part("xl/metadata.xml").unwrap(), after);
}

#[test]
fn a_type_found_and_a_future_found_but_no_cell_gives_a_cell_element() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}"#,
        future(BK_DA)
    );
    let (number, part, _) = given(&doc(&body));
    assert_eq!(number, 1);
    assert_eq!(part, doc(&format!("{body}{}", new_cell("", 1, 0))));
}
