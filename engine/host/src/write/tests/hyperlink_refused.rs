//! What the `hyperlink` op refuses, end to end: the whole diagnostic of each
//! refusal when the op is applied or the workbook is saved, and the order in
//! which they are checked.

use super::auto_filter::{OPEN, R, SAVE, found};
use super::hyperlink_book::{DATA, HEAD, book, link, link_rel, linked, links_of};
use super::{ADD, CREATE, ops};
use crate::support::{played, rels};
use serde_json::{Value, json};

/// The `op_refused` of the `hyperlink` op on line `line`.
fn refused(reason: &str, hint: &str, line: u64, pointer: &str) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": "hyperlink", "hint": hint},
        "location": {"line": line, "pointer": pointer},
    })
}

/// The last diagnostic of a session on `input` that is not `ok`: what stopped it,
/// after what was found in `input`.
fn last(lines: &[&str], input: &[u8]) -> Value {
    let (report, bytes) = played(&ops(lines), Some(input));
    assert_eq!(bytes, None, "{report}");
    let last = report["diagnostics"].as_array().unwrap().last().unwrap();
    json!({"code": last["code"], "args": last["args"], "location": last["location"]})
}

/// A sheet that holds a relationship whose target is no part, so that not all
/// of them are known.
fn unknown(links: &str) -> Vec<u8> {
    let missing = format!(r#"<Relationship Id="rId9" Type="{R}/image" Target="gone.png"/>"#);
    linked(links, &missing)
}

#[test]
fn the_sheet_the_destination_and_the_relationships_are_checked_in_this_order() {
    let other = |sheet: &str, rest: &str| {
        format!(r#"{{"op":"hyperlink","sheet":"{sheet}","range":"A1",{rest}}}"#)
    };
    let url = r#""url":"https://example.com/""#;
    let gone = r#""target":{"sheet":"Gone"}"#;
    let input = unknown("");
    let hint = "/xl/worksheets/_rels/sheet1.xml.rels";
    for (op, reason, hint, pointer) in [
        (other("Gone", gone), "sheet_missing", "", "/sheet"),
        (other("Chart", gone), "not_worksheet", "", "/sheet"),
        (other("Data", gone), "sheet_missing", "", "/target/sheet"),
        (
            other("Data", r#""target":{"sheet":"chart"}"#),
            "not_worksheet",
            "",
            "/target/sheet",
        ),
        (
            other("Data", r#""target":{"sheet":"Odd[1]"}"#),
            "sheet_name_invalid",
            "character",
            "/target/sheet",
        ),
        (
            other("Data", r#""definedName":"Gone""#),
            "defined_name_missing",
            "",
            "/definedName",
        ),
        // A name scoped to another sheet.
        (
            other("Data", r#""definedName":"Other""#),
            "defined_name_missing",
            "",
            "/definedName",
        ),
        (other("Data", url), "relationships_unknown", hint, "/sheet"),
    ] {
        assert_eq!(
            last(&[OPEN, &op, SAVE], &input),
            refused(reason, hint, 2, pointer),
            "{op}"
        );
    }
}

#[test]
fn a_destination_is_checked_on_a_sheet_the_session_added_too() {
    let op = |rest: &str| format!(r#"{{"op":"hyperlink","sheet":"Sheet1","range":"A1",{rest}}}"#);
    // The name of a table is not a defined name.
    let table = r#"{"op":"addTable","sheet":"Sheet1","name":"Sales","at":"J1","columns":["a"]}"#;
    for (rest, reason, pointer) in [
        (
            r#""target":{"sheet":"Gone"}"#,
            "sheet_missing",
            "/target/sheet",
        ),
        (
            r#""definedName":"Sales""#,
            "defined_name_missing",
            "/definedName",
        ),
    ] {
        assert_eq!(
            found(&[CREATE, ADD, table, &op(rest), SAVE], None),
            refused(reason, "", 4, pointer)
        );
    }
}

#[test]
fn relationships_that_are_not_all_known_matter_when_a_link_adds_or_removes_one() {
    let links = r#"<hyperlinks><hyperlink ref="A1" r:id="rId9"/><hyperlink ref="A2" location="Total"/></hyperlinks>"#;
    let input = unknown(links);
    let cells = r#""definedName":"Total""#;
    let hint = "/xl/worksheets/_rels/sheet1.xml.rels";
    assert_eq!(
        last(&[OPEN, &link("A1", cells), SAVE], &input),
        refused("relationships_unknown", hint, 2, "/sheet")
    );
    // Neither adds a relationship nor takes the place of a link that has one: both
    // are taken, and what stops the save is the fault the workbook had.
    assert_eq!(
        last(
            &[OPEN, &link("A2", cells), &link("A3", cells), SAVE],
            &input
        ),
        json!({
            "code": "relationship_target_missing",
            "args": {"partName": "/xl/worksheets/gone.png"},
            "location": {"relationshipId": "rId9", "relsPart": hint},
        })
    );
}

#[test]
fn links_that_share_a_cell_are_refused_at_the_later_op_when_the_workbook_is_saved() {
    let name = r#""definedName":"Total""#;
    let input = linked(
        r#"<hyperlinks><hyperlink ref="C1:D2" location="Total"/><hyperlink ref="D2:E3" location="Total"/></hyperlinks>"#,
        "",
    );
    // The two that the workbook had are not compared with each other.
    let (ok, _) = played(
        &format!("{OPEN}\n{}\n{SAVE}\n", link("A1", name)),
        Some(&input),
    );
    assert_eq!(ok["ok"], true, "{ok}");
    assert_eq!(
        found(&[OPEN, &link("B2:C2", name), SAVE], Some(&input)),
        refused("hyperlink_overlap", "C1:D2", 2, "/range")
    );
    assert_eq!(
        found(
            &[OPEN, &link("A5:B6", name), &link("A5", name), SAVE],
            Some(&input)
        ),
        refused("hyperlink_overlap", "A5:B6", 3, "/range")
    );
    let added = |range: &str| {
        format!(
            r#"{{"op":"hyperlink","sheet":"Sheet1","range":"{range}","target":{{"sheet":"Sheet1"}}}}"#
        )
    };
    assert_eq!(
        found(&[CREATE, ADD, &added("B2"), &added("A1:B2"), SAVE], None),
        refused("hyperlink_overlap", "B2", 4, "/range")
    );
}

#[test]
fn a_link_to_a_sheet_deleted_later_is_refused_at_the_first_such_op_after_the_overlaps() {
    let input = linked("", "");
    let to = |range: &str, sheet: &str| link(range, &format!(r#""target":{{"sheet":"{sheet}"}}"#));
    let delete = r#"{"op":"deleteSheet","sheet":"My Data"}"#;
    let on_odd = r#"{"op":"hyperlink","sheet":"Odd[1]","range":"A1","target":{"sheet":"My Data"}}"#;
    let again = r#"{"op":"addSheet","name":"My Data"}"#;
    assert_eq!(
        found(
            &[
                OPEN,
                &to("A9", "Data"),
                on_odd,
                &to("A1", "My Data"),
                delete,
                again,
                SAVE
            ],
            Some(&input)
        ),
        refused("hyperlink_sheet_deleted", "", 3, "/target/sheet")
    );
    let (first, second) = (to("A1", "My Data"), to("A1:B1", "Data"));
    assert_eq!(
        found(&[OPEN, &first, &second, delete, SAVE], Some(&input)),
        refused("hyperlink_overlap", "A1", 3, "/range")
    );
}

#[test]
fn links_that_markup_compatibility_hides_are_refused_once_an_op_changes_them() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let hidden = format!(
        r#"{HEAD}<mc:AlternateContent xmlns:mc="{mc}"><mc:Choice Requires="r"><hyperlinks><hyperlink ref="A1" location="Total"/></hyperlinks></mc:Choice></mc:AlternateContent></worksheet>"#
    );
    let input = book(&hidden, &rels(""));
    let refusal = json!({
        "code": "xml_schema_invalid",
        "args": {
            "offset": HEAD.len(),
            "reason": "unexpected_element",
            "name": "hyperlinks",
        },
        "location": {"part": format!("/{DATA}")},
    });
    for range in ["A1", "A5"] {
        let op = link(range, r#""definedName":"Total""#);
        assert_eq!(found(&[OPEN, &op, SAVE], Some(&input)), refusal);
    }
    // Another op leaves them as they are.
    let freeze = r#"{"op":"freezePanes","sheet":"Data","rows":1}"#;
    let (report, _) = played(&ops(&[OPEN, freeze, SAVE]), Some(&input));
    assert_eq!(report["ok"], true, "{report}");
}

#[test]
fn a_link_whose_id_is_no_relationship_is_taken_over() {
    let links = r#"<hyperlinks><hyperlink ref="A1" r:id="rId5"/></hyperlinks>"#;
    let input = linked(links, &link_rel("rId1", "https://example.com/1"));
    let op = link("A1", r#""url":"https://example.com/2""#);
    let (_, bytes) = super::auto_filter::written(&[OPEN, &op, SAVE], Some(&input));
    assert_eq!(
        links_of(&bytes),
        r#"<hyperlinks><hyperlink ref="A1" r:id="rId2"/></hyperlinks>"#
    );
}

#[test]
fn relationships_that_are_not_all_known_are_refused_before_the_limits() {
    let held = r#"<hyperlink ref="A1" location="Total"/>"#.repeat(65_530);
    let input = unknown(&format!("<hyperlinks>{held}</hyperlinks>"));
    let op = link("B1", r#""url":"https://example.com/""#);
    let hint = "/xl/worksheets/_rels/sheet1.xml.rels";
    assert_eq!(
        last(&[OPEN, &op, SAVE], &input),
        refused("relationships_unknown", hint, 2, "/sheet")
    );
}

#[test]
fn a_link_that_shares_its_relationship_is_refused_when_not_all_are_known() {
    let links = r#"<hyperlinks><hyperlink ref="A1" r:id="rId1"/><hyperlink ref="A2" r:id="rId1"/></hyperlinks>"#;
    let related = link_rel("rId1", "https://example.com/") + "<Relationship/>";
    let op = link("A1", r#""definedName":"Total""#);
    let hint = "/xl/worksheets/_rels/sheet1.xml.rels";
    // `rId1` would stay, as the link of `A2` names it.
    assert_eq!(
        last(&[OPEN, &op, SAVE], &linked(links, &related)),
        refused("relationships_unknown", hint, 2, "/sheet")
    );
}

#[test]
fn an_overlap_of_a_link_replaced_is_reported_at_the_line_of_the_op_that_replaced_it() {
    let name = r#""definedName":"Total""#;
    let (first, wide) = (link("A1", name), link("A1:B1", name));
    let input = linked("", "");
    assert_eq!(
        found(&[OPEN, &first, &wide, &first, SAVE], Some(&input)),
        refused("hyperlink_overlap", "A1:B1", 4, "/range")
    );
}

#[test]
fn a_wrapper_directly_inside_the_links_is_refused_at_its_place() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let before = format!(r#"{HEAD}<hyperlinks><hyperlink ref="A1" location="Total"/>"#);
    let input = book(
        &format!(
            r#"{before}<mc:AlternateContent xmlns:mc="{mc}"><mc:Choice Requires="r"><hyperlink ref="A2" location="Total"/></mc:Choice></mc:AlternateContent></hyperlinks></worksheet>"#
        ),
        &rels(""),
    );
    for range in ["A1", "A2", "A5"] {
        let op = link(range, r#""definedName":"Total""#);
        assert_eq!(
            found(&[OPEN, &op, SAVE], Some(&input)),
            json!({
                "code": "xml_schema_invalid",
                "args": {
                    "offset": before.len(),
                    "reason": "unexpected_element",
                    "name": "hyperlinks",
                },
                "location": {"part": format!("/{DATA}")},
            })
        );
    }
}
