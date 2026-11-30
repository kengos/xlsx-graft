//! Which elements the scan reads: only the first `metadataTypes`, only
//! elements of the main namespace as the items of `metadataTypes`, the
//! XLDAPR `futureMetadata` and `cellMetadata`, only `dynamicArrayProperties`
//! of the dynamic array namespace, an `rc` that is the one child of its `bk`
//! whatever it holds, and a `bk` that matches gives its number when it ends,
//! whatever follows it.

use super::existing::{BK_DA, TYPE_R, TYPE_X, doc, future};
use super::{given, new_bk, new_cell_bk, new_type};

/// The cell metadata that holds `bks`, as written by a part that is whole.
fn cells(bks: &str) -> String {
    format!(r#"<cellMetadata count="1">{bks}</cellMetadata>"#)
}

#[test]
fn only_the_first_metadata_types_is_read() {
    let first = format!(r#"<metadataTypes count="1">{TYPE_R}</metadataTypes>"#);
    let body = format!(
        r#"{first}<metadataTypes count="1">{TYPE_X}</metadataTypes>{}{}"#,
        future(BK_DA),
        cells(r#"<bk><rc t="2" v="0"/></bk>"#)
    );
    let (number, part, _) = given(&doc(&body));
    let after = body
        .replacen(
            &first,
            &format!(
                r#"<metadataTypes count="2">{TYPE_R}{}</metadataTypes>"#,
                new_type("")
            ),
            1,
        )
        .replacen(
            "</cellMetadata>",
            &format!("{}</cellMetadata>", new_cell_bk("", 2, 0)),
            1,
        )
        .replacen(
            r#"<cellMetadata count="1">"#,
            r#"<cellMetadata count="2">"#,
            1,
        );
    assert_eq!(number, 2);
    assert_eq!(part, doc(&after));
}

#[test]
fn an_item_of_another_namespace_is_not_counted_in_metadata_types_future_metadata_or_cell_metadata()
{
    // A `metadataType` of XLDAPR in another namespace is not the type, and
    // does not take a position either.
    let types = r#"<metadataTypes count="1"><o:metadataType xmlns:o="urn:o" name="XLDAPR"/></metadataTypes>"#;
    let body = format!(
        "{types}{}{}",
        future(BK_DA),
        cells(r#"<bk><rc t="1" v="0"/></bk>"#)
    );
    let (number, part, _) = given(&doc(&body));
    let after = body
        .replacen(
            "</metadataTypes>",
            &format!("{}</metadataTypes>", new_type("")),
            1,
        )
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
    assert_eq!(number, 2);
    assert_eq!(part, doc(&after));
    // A `bk` of another namespace before the one that is wanted does not
    // move the `v` (0) or the number (1) of it.
    let other = r#"<o:bk xmlns:o="urn:o"/>"#;
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}{}"#,
        future(&format!("{other}{BK_DA}")),
        cells(&format!(r#"{other}<bk><rc t="1" v="0"/></bk>"#))
    );
    let (number, _, copied) = given(&doc(&body));
    assert_eq!((number, copied), (1, true));
}

#[test]
fn only_dynamic_array_properties_of_the_dynamic_array_namespace_make_a_bk_dynamic() {
    let others = [
        r#"<xda:other fDynamic="1"/>"#,
        r#"<o:dynamicArrayProperties xmlns:o="urn:o" fDynamic="1"/>"#,
    ];
    for other in others {
        let bk = format!(r#"<bk><extLst><ext uri="u">{other}</ext></extLst></bk>"#);
        let body = format!(
            r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}{}"#,
            future(&bk),
            cells(r#"<bk><rc t="1" v="0"/></bk>"#)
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
        assert_eq!(number, 2, "{other}");
        assert_eq!(part, doc(&after), "{other}");
    }
}

#[test]
fn an_element_inside_the_rc_is_not_counted_as_a_child_of_the_bk() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}{}"#,
        future(BK_DA),
        cells(r#"<bk><rc t="1" v="0"><x><y/></x></rc></bk>"#)
    );
    let (number, _, copied) = given(&doc(&body));
    assert_eq!((number, copied), (1, true));
}

#[test]
fn a_bk_that_matches_is_used_when_another_bk_follows_it() {
    let body = format!(
        r#"<metadataTypes count="1">{TYPE_X}</metadataTypes>{}{}"#,
        future(BK_DA),
        cells(r#"<bk><rc t="1" v="0"/></bk><bk><rc t="1" v="5"/></bk>"#)
    );
    let (number, _, copied) = given(&doc(&body));
    assert_eq!((number, copied), (1, true));
}
