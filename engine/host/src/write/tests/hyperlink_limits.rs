//! The limits on the links of the `hyperlink` ops, end to end: each at the most it
//! takes, whose workbook the session then verifies, and one past it.

use super::auto_filter::{OPEN, SAVE, found, written};
use super::hyperlink_book::{link, link_rel, linked, links_of, part};
use super::{ADD, CREATE};
use serde_json::{Value, json};

const MAX_LINKS: usize = 65_530;
const MAX_BYTES: usize = 15_728_640;

/// What a link to a URL of `&` alone after [`START`] takes, when the URL has the
/// most UTF-16 code units: 160, and five bytes for each `&`.
const LARGEST: usize = 160 + START.len() + 5 * (2_079 - START.len());
const START: &str = "https://example.com/?";

/// How many links of [`LARGEST`] bytes are held at most, and the bytes left then.
const FULL: usize = MAX_BYTES / LARGEST;
const LEFT: usize = MAX_BYTES % LARGEST;

fn limit(reason: &str, max: usize, line: usize) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": "hyperlink", "hint": "", "max": max},
        "location": {"line": line, "pointer": "/op"},
    })
}

/// The op that adds the link of the row `row` of the sheet `Sheet1`.
fn added(row: usize, rest: &str) -> String {
    format!(r#"{{"op":"hyperlink","sheet":"Sheet1","range":"A{row}",{rest}}}"#)
}

/// The key `url` of [`START`] and `text`.
fn url(text: &str) -> String {
    format!(r#""url":"{START}{text}""#)
}

/// The `url` of a link that takes [`LARGEST`] bytes.
fn largest() -> String {
    url(&"&".repeat(2_079 - START.len()))
}

/// The `url` of a link that takes `bytes` bytes.
fn taking(bytes: usize) -> String {
    url(&"a".repeat(bytes - 160 - START.len()))
}

/// The session `first`, `ops` and a `save`.
fn session<'a>(first: &[&'a str], ops: &'a [String]) -> Vec<&'a str> {
    let ops = ops.iter().map(String::as_str);
    first.iter().copied().chain(ops).chain([SAVE]).collect()
}

#[test]
fn a_session_adds_65_530_links_and_no_more() {
    let to = r#""target":{"sheet":"Sheet1"}"#;
    let mut ops: Vec<String> = (1..=MAX_LINKS).map(|row| added(row, to)).collect();
    // A link in place of one is not one more.
    ops.push(added(1, r#""target":{"sheet":"Sheet1","range":"B2"}"#));
    let (_, bytes) = written(&session(&[CREATE, ADD], &ops), None);
    let sheet = part(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(sheet.matches("<hyperlink ").count(), MAX_LINKS);

    ops.push(added(MAX_LINKS + 1, to));
    assert_eq!(
        found(&session(&[CREATE, ADD], &ops), None),
        limit("hyperlinks_too_many", MAX_LINKS, MAX_LINKS + 4)
    );
    // Those of a sheet that was deleted are not counted.
    let other = r#"{"op":"addSheet","name":"Other"}"#;
    let on_other = ops[0].replace("Sheet1", "Other");
    let delete = r#"{"op":"deleteSheet","sheet":"Sheet1"}"#;
    ops.pop();
    ops.extend([other, delete, &on_other].map(str::to_owned));
    written(&session(&[CREATE, ADD], &ops), None);
}

#[test]
fn a_sheet_that_has_links_takes_them_up_to_65_530() {
    let held: String = (1..MAX_LINKS)
        .map(|row| format!(r#"<hyperlink ref="A{row}" location="Total"/>"#))
        .collect();
    let input = linked(&format!("<hyperlinks>{held}</hyperlinks>"), "");
    let to = r#""definedName":"Total""#;
    let ops = [link("B1", to), link("A1", to), link("B1", to)];
    let (_, bytes) = written(&session(&[OPEN], &ops), Some(&input));
    assert_eq!(links_of(&bytes).matches("<hyperlink ").count(), MAX_LINKS);

    let ops = [link("B1", to), link("B2", to)];
    assert_eq!(
        found(&session(&[OPEN], &ops), Some(&input)),
        limit("hyperlinks_too_many", MAX_LINKS, 3)
    );
}

#[test]
fn the_links_of_a_session_take_15_mib_and_no_more() {
    let mut ops: Vec<String> = (1..=FULL).map(|row| added(row, &largest())).collect();
    ops.push(added(FULL + 1, &taking(LEFT)));
    let (_, bytes) = written(&session(&[CREATE, ADD], &ops), None);
    let related = part(&bytes, "xl/worksheets/_rels/sheet2.xml.rels");
    assert!(related.len() < 16 * 1024 * 1024, "{}", related.len());

    // The one that is replaced is not counted, and one byte more is too much.
    ops.push(added(FULL + 1, &taking(LEFT + 1)));
    assert_eq!(
        found(&session(&[CREATE, ADD], &ops), None),
        limit("held_text_too_large", MAX_BYTES, FULL + 4)
    );
}

#[test]
fn the_texts_of_a_link_count_as_they_are_written() {
    let fill: Vec<String> = (1..=FULL).map(|row| added(row, &largest())).collect();
    let sheet = r#"{"op":"addSheet","name":"My & Data"}"#;
    let name = r#"{"op":"setDefinedName","name":"Né","formula":"1"}"#;
    let last = |rest: &str, more: usize| {
        let mut ops = fill.clone();
        // What the link `rest` takes without `more` is left.
        ops.push(added(FULL + 1, &taking(LEFT - more)));
        ops.push(added(FULL + 2, rest));
        ops
    };
    for (rest, takes) in [
        // `'My &amp; Data'!A1`, and `a&quot;_x005F_x0041_`.
        (
            r#""target":{"sheet":"my & data"},"tooltip":"a\"_x0041_""#,
            160 + 18 + 20,
        ),
        (r#""definedName":"Né""#, 160 + 3),
        (r#""url":"https://e.com/é#&""#, 160 + 16 + 5),
    ] {
        let start = [CREATE, ADD, sheet, name];
        written(&session(&start, &last(rest, takes)), None);
        assert_eq!(
            found(&session(&start, &last(rest, takes - 1)), None),
            limit("held_text_too_large", MAX_BYTES, FULL + 6),
            "{rest}"
        );
    }
}

#[test]
fn the_relationships_a_sheet_has_count_for_a_link_that_adds_one() {
    let target = START.to_owned() + &"&amp;".repeat(2_079 - START.len());
    let related: String = (1..=FULL)
        .map(|n| link_rel(&format!("rId{n}"), &target))
        .collect();
    let held: String = (1..=FULL)
        .map(|n| format!(r#"<hyperlink ref="A{n}" r:id="rId{n}"/>"#))
        .collect();
    let input = linked(&format!("<hyperlinks>{held}</hyperlinks>"), &related);
    let most = link("B1", &taking(LEFT));
    written(&[OPEN, &most, SAVE], Some(&input));
    let refused = limit("held_text_too_large", MAX_BYTES, 2);
    let more = link("B1", &taking(LEFT + 1));
    assert_eq!(found(&[OPEN, &more, SAVE], Some(&input)), refused);
    // The relationship of the link replaced counts until the workbook is saved.
    let again = link("A1", &largest());
    assert_eq!(found(&[OPEN, &again, SAVE], Some(&input)), refused);
    // A link without a relationship does not add to those of the sheet.
    let tooltip = "t".repeat(255);
    let cells: Vec<String> = (1..10)
        .map(|n| {
            let rest = format!(r#""definedName":"Total","tooltip":"{tooltip}""#);
            link(&format!("B{n}"), &rest)
        })
        .collect();
    written(&session(&[OPEN], &cells), Some(&input));
}

#[test]
fn the_bytes_of_a_link_replaced_and_of_a_sheet_deleted_are_free_again() {
    let mut ops: Vec<String> = (1..=FULL).map(|row| added(row, &largest())).collect();
    ops.push(added(FULL + 1, &taking(LEFT)));
    ops.push(added(1, &largest()));
    let on_other = ops[0].replace("Sheet1", "Other");
    ops.extend(
        [
            r#"{"op":"addSheet","name":"Other"}"#,
            r#"{"op":"deleteSheet","sheet":"Sheet1"}"#,
            &on_other,
        ]
        .map(str::to_owned),
    );
    let (_, bytes) = written(&session(&[CREATE, ADD], &ops), None);
    // The name of the part of the sheet deleted is free too.
    let sheet = part(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(sheet.matches("<hyperlink ").count(), 1);
}

/// The ops that add to the sheet `Data` the most links a session adds, which
/// take the most bytes.
fn both_limits() -> Vec<String> {
    let even = MAX_BYTES / MAX_LINKS;
    let last = MAX_BYTES - even * (MAX_LINKS - 1);
    let even = taking(even);
    let mut ops: Vec<String> = (1..MAX_LINKS)
        .map(|row| link(&format!("A{row}"), &even))
        .collect();
    ops.push(link(&format!("A{MAX_LINKS}"), &taking(last)));
    ops
}

#[test]
fn a_link_past_both_limits_is_one_link_too_many_and_a_sheet_deleted_frees_both() {
    let input = linked("", "");
    let mut ops = both_limits();
    let more = largest();
    ops.push(link("B1", &more));
    assert_eq!(
        found(&session(&[OPEN], &ops), Some(&input)),
        limit("hyperlinks_too_many", MAX_LINKS, MAX_LINKS + 2)
    );
    ops.pop();
    // The workbook had the sheet `Data`.
    let delete = r#"{"op":"deleteSheet","sheet":"Data"}"#;
    let on_other = link("B1", &more).replace("Data", "My Data");
    ops.extend([delete.to_owned(), on_other]);
    let (_, bytes) = written(&session(&[OPEN], &ops), Some(&input));
    let sheet = part(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(sheet.matches("<hyperlink ").count(), 1);
}
