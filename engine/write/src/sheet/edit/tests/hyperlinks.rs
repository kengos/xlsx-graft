//! `add_hyperlink` and `remove_hyperlinks`: what is written of the `hyperlinks`
//! of a part, which relationships are left out with the links removed, and
//! what is refused.

use super::wrapped::MC;
use super::{NS, R, SHEET, outcome, part, r, refusal, run_in, text, zip};
use crate::sheet::{Hyperlink, SheetEdit};
use crate::{PackageEdit, WriteError, WriteLimits};
use xlsx_graft_diagnostics::Diagnostics;

const RELS: &str = "/xl/worksheets/_rels/sheet1.xml.rels";

/// A worksheet of `body` whose root binds `r` to the relationships.
fn sheet(body: &str) -> String {
    format!(r#"<worksheet xmlns="{NS}" xmlns:r="{R}">{body}</worksheet>"#)
}

fn link(range: &str, id: Option<&str>, location: Option<&str>) -> Hyperlink {
    Hyperlink {
        range: r(range),
        relationship_id: id.map(str::to_owned),
        location: location.map(str::to_owned),
        tooltip: None,
    }
}

fn add(edit: &mut SheetEdit) {
    edit.add_hyperlink(link("C3", Some("rId7"), Some("top")));
}

const NEW: &str = r#"<hyperlink ref="C3" r:id="rId7" location="top"/>"#;

/// A worksheet whose `hyperlinks` hold `links`.
fn with(links: &str) -> String {
    sheet(&format!(
        "<sheetData/><hyperlinks>{links}</hyperlinks><pageMargins/>"
    ))
}

/// The package of the sheet `xml` whose relationships are `rels`.
fn linked(xml: &str, rels: &str) -> Vec<u8> {
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
    );
    zip(&[xml], &[(&RELS[1..], "", &rels)])
}

fn external(id: &str, kind: &str) -> String {
    format!(
        r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="https://example.com/{id}" TargetMode="External"/>"#
    )
}

#[test]
fn a_part_with_no_hyperlinks_gets_one_where_the_schema_puts_it() {
    let xml = |links: &str| sheet(&format!("<sheetData/>{links}<pageMargins/>"));
    assert_eq!(
        text(&xml(""), |edit| {
            add(edit);
            edit.add_hyperlink(link("D1:E2", None, Some("'My Data'!B2")));
        }),
        xml(&format!(
            r#"<hyperlinks>{NEW}<hyperlink ref="D1:E2" location="'My Data'!B2"/></hyperlinks>"#
        ))
    );
}

#[test]
fn a_link_is_added_after_those_of_the_part_which_stay_as_they_are() {
    let held = concat!(
        "\n  <!--c--><hyperlink ref='A1' r:id=\"rId1\" display='x' xr:uid=\"{0}\" xmlns:xr=\"urn:x\"/>",
        r#"<hyperlink ref="B1" location="Old!A1"><extLst><ext uri="u"/></extLst></hyperlink><x/>"#
    );
    assert_eq!(text(&with(held), add), with(&format!("{held}{NEW}")));
    let empty = sheet("<sheetData/><hyperlinks/>");
    let filled = sheet(&format!("<sheetData/><hyperlinks>{NEW}</hyperlinks>"));
    assert_eq!(text(&empty, add), filled);
}

#[test]
fn the_text_of_a_link_is_escaped_as_an_xstring_and_then_for_xml() {
    let written = text(&with(""), |edit| {
        edit.add_hyperlink(Hyperlink {
            tooltip: Some("_x0041_ \"&\"".to_owned()),
            ..link("A1:A1", None, Some("Data_x0041_!A1"))
        });
    });
    assert_eq!(
        written,
        with(
            r#"<hyperlink ref="A1" location="Data_x005F_x0041_!A1" tooltip="_x005F_x0041_ &quot;&amp;&quot;"/>"#
        )
    );
}

#[test]
fn every_link_with_the_corners_of_the_range_is_removed_and_no_other() {
    let keep = r#"<hyperlink ref="A1:B2" location="c"/><hyperlink ref="nothing" location="d"/>"#;
    let xml = with(&format!(
        r#"<hyperlink ref="A1" location="a"/>{keep}<hyperlink ref="A1:A1" location="b"><extLst/></hyperlink>"#
    ));
    let after = text(&xml, |edit| {
        assert_eq!(edit.hyperlink_count(), 4);
        let ranges: Vec<String> = edit.hyperlink_ranges().map(|r| r.reference()).collect();
        assert_eq!(ranges, ["A1", "A1:B2", "A1"]);
        assert!(!edit.hyperlink_has_relationship(r("A1")));
        assert_eq!(edit.remove_hyperlinks(r("A1")), 2);
        assert_eq!(edit.remove_hyperlinks(r("A1")), 0);
        assert_eq!(edit.remove_hyperlinks(r("B2")), 0);
        add(edit);
        assert_eq!(edit.hyperlink_count(), 3);
        assert_eq!(edit.hyperlink_ranges().count(), 1);
    });
    assert_eq!(after, with(&format!("{keep}{NEW}")));
}

#[test]
fn hyperlinks_left_with_no_link_are_not_written() {
    let none = sheet("<sheetData/><pageMargins/>");
    let removed = |xml: &str| {
        text(xml, |edit| {
            edit.remove_hyperlinks(r("A1"));
        })
    };
    assert_eq!(removed(&with(r#"<hyperlink ref="A1"/>"#)), none);
    // A call that removes nothing changes nothing.
    assert_eq!(removed(&with("")), with(""));
}

#[test]
fn a_relationship_that_only_links_removed_use_is_left_out() {
    let link = |range: &str, id: &str| format!(r#"<hyperlink ref="{range}" r:id="{id}"/>"#);
    let xml = with(
        &[
            link("A1", "rId1"),
            link("A2", "rId2"),
            link("A3", "rId2"),
            link("A4", "rId3"),
            link("A4", "rId3"),
            link("A5", "rId4"),
            link("A6", "rId5"),
            link("A7", "rId9"),
        ]
        .concat(),
    );
    let drawing =
        format!(r#"<Relationship Id="rId5" Type="{R}/hyperlink" Target="/xl/workbook.xml"/>"#);
    let kept = [
        external("rId2", "hyperlink"),
        external("rId4", "oleObject"),
        drawing,
    ]
    .concat();
    let rels = [
        external("rId1", "hyperlink"),
        kept.clone(),
        external("rId3", "hyperlink"),
    ]
    .concat();
    let output = run_in(linked(&xml, &rels), |edit| {
        for range in ["A1", "A2", "A4", "A5", "A6", "A7"] {
            assert!(edit.hyperlink_has_relationship(r(range)));
            edit.remove_hyperlinks(r(range));
        }
    });
    assert_eq!(output.sheet(), with(&link("A3", "rId2")));
    // `rId2` has a use, `rId4` is not of a link, `rId5` is not to the outside.
    assert!(
        output
            .part(RELS)
            .contains(&format!(">{kept}</Relationships>"))
    );
}

#[test]
fn a_link_removed_whose_relationships_are_not_all_known_is_refused() {
    let xml = with(r#"<hyperlink ref="A1" r:id="rId1"/><hyperlink ref="A2" r:id="rId2"/>"#);
    let rels = external("rId1", "hyperlink") + "<Relationship/>";
    let mut diagnostics = Diagnostics::new();
    let limits = xlsx_graft_package::Limits::default();
    let bytes = std::io::Cursor::new(linked(&xml, &rels));
    let mut package = xlsx_graft_package::Package::open(bytes, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    let limits = WriteLimits::default();
    let mut edit = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    assert!(edit.hyperlink_has_relationship(r("A2")));
    edit.remove_hyperlinks(r("A1"));
    let error = edit.apply(&mut PackageEdit::new(package)).unwrap_err();
    assert!(matches!(error, WriteError::RelationshipsUnknown { .. }));
}

#[test]
fn the_prefixes_are_the_ones_the_part_binds() {
    let root =
        |body: &str| format!(r#"<x:worksheet xmlns:x="{NS}" xmlns:rel="{R}">{body}</x:worksheet>"#);
    let new = r#"<x:hyperlink ref="C3" rel:id="rId7" location="top"/>"#;
    let held = r#"<x:hyperlink ref="A1" rel:id="rId1"/>"#;
    assert_eq!(
        text(&root("<x:sheetData/>"), add),
        root(&format!("<x:sheetData/><x:hyperlinks>{new}</x:hyperlinks>"))
    );
    assert_eq!(
        text(
            &root(&format!(
                "<x:sheetData/><x:hyperlinks>{held}</x:hyperlinks>"
            )),
            |edit| {
                assert!(edit.hyperlink_has_relationship(r("A1")));
                add(edit);
            }
        ),
        root(&format!(
            "<x:sheetData/><x:hyperlinks>{held}{new}</x:hyperlinks>"
        ))
    );
    // The start tag of the `hyperlinks` gives `r` another namespace.
    let rebound = |links: &str| {
        sheet(&format!(
            r#"<sheetData/><hyperlinks xmlns:r="urn:r">{links}</hyperlinks>"#
        ))
    };
    let held = r#"<hyperlink ref="A1" r:id="rId1"/>"#;
    assert_eq!(
        text(&rebound(held), |edit| {
            assert!(!edit.hyperlink_has_relationship(r("A1")));
            add(edit);
        }),
        rebound(&format!(
            r#"{held}<hyperlink ref="C3" xmlns:r="{R}" r:id="rId7" location="top"/>"#
        ))
    );
}

#[test]
fn hyperlinks_twice_or_out_of_order_or_hidden_by_a_wrapper_are_refused() {
    let wrapped = |inside: &str| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x">{inside}</mc:Choice></mc:AlternateContent>"#
        )
    };
    let links = format!(r#"<hyperlinks>{NEW}</hyperlinks>"#);
    for body in [
        format!("<sheetData/>{links}{links}"),
        format!("<sheetData/><pageMargins/>{links}"),
        format!("<sheetData/>{}", wrapped(&links)),
        format!("<sheetData/><pageMargins/>{}", wrapped(&links)),
        format!("<sheetData/><hyperlinks>{}</hyperlinks>", wrapped(NEW)),
    ] {
        let refused = refusal(&sheet(&body), add);
        assert!(refused.contains("hyperlinks"), "{body}: {refused}");
        // Another call writes them as they are.
        let merged = outcome(&sheet(&body), |edit| edit.merge(r("A1:B2")).unwrap());
        let written = merged.unwrap();
        assert!(written.contains(&body["<sheetData/>".len()..]), "{written}");
    }
    // One deeper in a link is written as it is.
    let deep = format!(
        r#"<hyperlink ref="A1"><extLst>{}</extLst></hyperlink>"#,
        wrapped("<ext/>")
    );
    assert_eq!(text(&with(&deep), add), with(&format!("{deep}{NEW}")));
}

#[test]
fn a_link_never_declares_the_relationships_with_the_prefix_of_its_element() {
    // `r` is of the main namespace where the `hyperlinks` is, and nothing but
    // its name says so.
    let root = |links: &str| {
        format!(r#"<x:worksheet xmlns:x="{NS}" xmlns:r="{NS}"><x:sheetData/>{links}</x:worksheet>"#)
    };
    let id = format!(r#"xmlns:rel="{R}" rel:id="rId7" location="top""#);
    assert_eq!(
        text(&root("<r:hyperlinks/>"), add),
        root(&format!(
            r#"<r:hyperlinks><r:hyperlink ref="C3" {id}/></r:hyperlinks>"#
        ))
    );
    let id = format!(r#"xmlns:r="{R}" r:id="rId7" location="top""#);
    assert_eq!(
        text(&root(""), add),
        root(&format!(
            r#"<x:hyperlinks><x:hyperlink ref="C3" {id}/></x:hyperlinks>"#
        ))
    );
}

#[test]
fn only_an_attribute_of_the_relationships_keeps_a_relationship_of_a_link_removed() {
    let held = r#"<hyperlink ref="A1" r:id="rId1"/><hyperlink ref="A1" r:id="rId2"/>"#;
    // A `hyperlink` that is not in the `hyperlinks` is something else.
    let others = r#"<extLst><ext xmlns:x="urn:x" id="rId1" x:id="rId1"><hyperlink r:link="rId2"/></ext></extLst>"#;
    let xml = |links: &str| sheet(&format!("<sheetData/>{links}{others}"));
    let rels = external("rId1", "hyperlink") + &external("rId2", "hyperlink");
    let before = linked(&xml(&format!("<hyperlinks>{held}</hyperlinks>")), &rels);
    let output = run_in(before, |edit| {
        assert_eq!(edit.remove_hyperlinks(r("A1")), 2);
    });
    assert_eq!(output.sheet(), xml(""));
    let kept = external("rId2", "hyperlink");
    let part = output.part(RELS);
    assert!(part.contains(&format!(">{kept}</Relationships>")), "{part}");
}

#[test]
fn each_of_the_relationships_one_element_names_stays() {
    let held: String = (1..=4)
        .map(|n| format!(r#"<hyperlink ref="A1" r:id="rId{n}"/>"#))
        .collect();
    let others = r#"<extLst><ext r:embed="rId1" n="1" r:link="rId2" r:id="rId4"/></extLst>"#;
    let xml = |links: &str| sheet(&format!("<sheetData/>{links}{others}"));
    let rels = ["rId1", "rId2", "rId3", "rId4"].map(|id| external(id, "hyperlink"));
    let before = linked(
        &xml(&format!("<hyperlinks>{held}</hyperlinks>")),
        &rels.concat(),
    );
    let output = run_in(before, |edit| {
        assert_eq!(edit.remove_hyperlinks(r("A1")), 4);
    });
    assert_eq!(output.sheet(), xml(""));
    let [first, second, _, last] = &rels;
    let part = output.part(RELS);
    assert!(
        part.contains(&format!(">{first}{second}{last}</Relationships>")),
        "{part}"
    );
}

#[test]
fn a_sheet_with_no_relationship_to_take_out_keeps_all_it_has() {
    let others = r#"<drawing r:id="rId1"/><legacyDrawing r:id="rId2"/>"#;
    let held = r#"<hyperlink ref="A1" r:id="rId2"/>"#;
    let xml = |links: &str| {
        sheet(&format!(
            "<sheetData/><hyperlinks>{links}</hyperlinks>{others}"
        ))
    };
    let inside =
        format!(r#"<Relationship Id="rId1" Type="{R}/hyperlink" Target="/xl/workbook.xml"/>"#);
    let rels = inside + &external("rId2", "oleObject");
    let output = run_in(linked(&xml(held), &rels), |edit| {
        assert!(edit.hyperlink_has_relationship(r("A1")));
        assert_eq!(edit.remove_hyperlinks(r("A1")), 1);
        add(edit);
    });
    assert_eq!(output.sheet(), xml(NEW));
    let part = output.part(RELS);
    assert!(part.contains(&format!(">{rels}</Relationships>")), "{part}");
}
