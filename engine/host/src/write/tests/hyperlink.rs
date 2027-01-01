//! The `hyperlink` op end to end through the public functions, on a sheet the
//! session added and on a sheet the workbook had: the whole worksheet, the whole
//! Relationships part and the whole result of each session.

use super::auto_filter::{ADDED, OPEN, SAVE, STRICT, written};
use super::existing_cells::workbook_with;
use super::hyperlink_book::{
    DATA_RELS, LINK, STRICT_R, book, link, link_rel, linked, links_of, part, relationships_of,
    strict,
};
use super::{ADD, CREATE, DATES};
use crate::support::{rels, zip_entry, zip_names};
use serde_json::json;

/// The four links of the reference, on the sheet `Report`.
const FOUR: [&str; 4] = [
    r#"{"op":"hyperlink","sheet":"Report","range":"A1","url":"https://example.com/?a=1&b=2","tooltip":"Open"}"#,
    r#"{"op":"hyperlink","sheet":"Report","range":"A2:B2","target":{"sheet":"My Data","range":"B2"}}"#,
    r#"{"op":"hyperlink","sheet":"Report","range":"A3","definedName":"Total"}"#,
    r#"{"op":"hyperlink","sheet":"Report","range":"A4","url":"https://example.com/guide#top"}"#,
];

/// What a sheet has for [`FOUR`].
const LINKS: &str = concat!(
    r#"<hyperlinks><hyperlink ref="A1" r:id="rId1" tooltip="Open"/>"#,
    r#"<hyperlink ref="A2:B2" location="'My Data'!B2"/><hyperlink ref="A3" location="Total"/>"#,
    r#"<hyperlink ref="A4" r:id="rId2" location="top"/></hyperlinks>"#,
);

/// The Relationships part of a sheet with [`FOUR`], of the type `kind`.
fn relationships(kind: &str) -> String {
    let declaration = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";
    let link = |id: &str, target: &str| {
        format!(
            r#"<Relationship Id="{id}" Type="{kind}" Target="{target}" TargetMode="External"/>"#
        )
    };
    let links = [
        link("rId1", "https://example.com/?a=1&amp;b=2"),
        link("rId2", "https://example.com/guide"),
    ];
    declaration.to_owned() + &rels(&links.concat())
}

const TRANSITIONAL_LINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

#[test]
fn a_sheet_added_is_given_links_to_a_url_cells_and_a_defined_name() {
    let mut lines = vec![
        CREATE,
        r#"{"op":"addSheet","name":"Report"}"#,
        r#"{"op":"addSheet","name":"My Data"}"#,
        r#"{"op":"setDefinedName","name":"Total","formula":"Report!$A$1"}"#,
    ];
    lines.extend(FOUR);
    lines.push(DATES);
    let (report, bytes) = written(&lines, None);
    assert_eq!(
        report["sheets"],
        json!([
            {"name": "Report", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
            {"name": "My Data", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
        ])
    );
    assert_eq!(
        part(&bytes, "xl/worksheets/sheet2.xml"),
        format!(
            r#"{ADDED}<dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/><sheetData/>{LINKS}</worksheet>"#
        )
    );
    assert_eq!(
        part(&bytes, "xl/worksheets/_rels/sheet2.xml.rels"),
        relationships(TRANSITIONAL_LINK)
    );
    let names = zip_names(&bytes);
    assert!(!names.contains(&"xl/worksheets/_rels/sheet3.xml.rels".to_owned()));
    let book = part(&bytes, "xl/workbook.xml");
    assert!(!book.contains("fullCalcOnLoad"), "{book}");
}

/// A workbook of the sheets `Report` and `My Data`.
fn two_sheets(strict: bool) -> Vec<u8> {
    let main = if strict {
        STRICT
    } else {
        super::auto_filter::MAIN
    };
    let sheet = format!(r#"<worksheet xmlns="{main}"><sheetData/></worksheet>"#);
    let sheets = [("Report", sheet.as_str()), ("My Data", sheet.as_str())];
    workbook_with(&sheets, None, ("", strict))
}

#[test]
fn a_sheet_the_workbook_had_is_given_the_same_links() {
    let name = r#"{"op":"setDefinedName","name":"Total","formula":"Report!$A$1"}"#;
    let transitional = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let strict = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    for (is_strict, main, r) in [
        (false, super::auto_filter::MAIN, transitional),
        (true, STRICT, strict),
    ] {
        let mut lines = vec![OPEN, name];
        lines.extend(FOUR);
        lines.push(SAVE);
        let (report, bytes) = written(&lines, Some(&two_sheets(is_strict)));
        assert_eq!(
            report["sheets"],
            json!([
                {"name": "Report", "added": false, "firstRow": null, "lastRow": null, "rowsOp": null},
                {"name": "My Data", "added": false, "firstRow": null, "lastRow": null, "rowsOp": null},
            ])
        );
        // The root of the sheet declares no prefix for the `id`.
        let links = LINKS.replace("r:id", &format!(r#"xmlns:r="{r}" r:id"#));
        assert_eq!(
            part(&bytes, "xl/worksheets/sheet1.xml"),
            format!(r#"<worksheet xmlns="{main}"><sheetData/>{links}</worksheet>"#)
        );
        assert_eq!(
            part(&bytes, "xl/worksheets/_rels/sheet1.xml.rels"),
            relationships(&format!("{r}/hyperlink"))
        );
    }
}

#[test]
fn a_sheet_added_to_a_strict_workbook_has_links_of_the_strict_type() {
    let lines = [
        OPEN,
        ADD,
        r#"{"op":"hyperlink","sheet":"Sheet1","range":"A1","url":"HTTPS://example.com/#"}"#,
        r#"{"op":"hyperlink","sheet":"Sheet1","range":"B1","url":"mailto:a@example.com?subject=Hi#x"}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&two_sheets(true)));
    let kind = "http://purl.oclc.org/ooxml/officeDocument/relationships/hyperlink";
    let related = part(&bytes, "xl/worksheets/_rels/sheet3.xml.rels");
    let link = |id: &str, target: &str| {
        format!(
            r#"<Relationship Id="{id}" Type="{kind}" Target="{target}" TargetMode="External"/>"#
        )
    };
    // A `#` with nothing after it stays in the target.
    let expected = [
        link("rId1", "HTTPS://example.com/#"),
        link("rId2", "mailto:a@example.com?subject=Hi"),
    ];
    assert!(related.ends_with(&rels(&expected.concat())), "{related}");
    let sheet = part(&bytes, "xl/worksheets/sheet3.xml");
    let links = r#"<hyperlinks><hyperlink ref="A1" r:id="rId1"/><hyperlink ref="B1" r:id="rId2" location="x"/></hyperlinks></worksheet>"#;
    assert!(sheet.ends_with(links), "{sheet}");
}

#[test]
fn the_links_added_follow_those_of_the_part_in_the_order_of_their_cells() {
    let input = linked(
        r#"<hyperlinks><hyperlink ref="C9" location="Total"/><hyperlink ref="B1" r:id="rId7"/></hyperlinks>"#,
        &link_rel("rId7", "https://example.com/old"),
    );
    let lines = [
        OPEN,
        &link("B2", r#""definedName":"total""#),
        &link("C1", r#""url":"https://example.com/c""#),
        &link("A2", r#""target":{"sheet":"my data"}"#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        links_of(&bytes),
        concat!(
            r#"<hyperlinks><hyperlink ref="C9" location="Total"/><hyperlink ref="B1" r:id="rId7"/>"#,
            r#"<hyperlink ref="C1" r:id="rId1"/><hyperlink ref="A2" location="'My Data'!A1"/>"#,
            r#"<hyperlink ref="B2" location="total"/></hyperlinks>"#,
        )
    );
    assert_eq!(
        relationships_of(&bytes),
        link_rel("rId7", "https://example.com/old") + &link_rel("rId1", "https://example.com/c")
    );
}

#[test]
fn a_link_takes_the_place_of_those_of_the_same_range_and_of_what_only_they_used() {
    let input = linked(
        concat!(
            r#"<hyperlinks><hyperlink ref="A1" r:id="rId1" display="x"/><hyperlink ref="B1" r:id="rId2"/>"#,
            r#"<hyperlink ref="$A$1" r:id="rId3"/><hyperlink ref="A1:A1" r:id="rId2"/>"#,
            r#"<hyperlink ref="C1" r:id="rId4" future="kept"/></hyperlinks>"#,
            r#"<extLst><ext uri="{1}"><kept/></ext></extLst>"#,
        ),
        &[
            link_rel("rId1", "https://example.com/1"),
            link_rel("rId2", "https://example.com/2"),
            link_rel("rId3", "https://example.com/3"),
            link_rel("rId4", "https://example.com/4"),
        ]
        .concat(),
    );
    let lines = [
        OPEN,
        &link("A1", r#""url":"https://example.com/first""#),
        &link("A1", r#""url":"https://example.com/last","tooltip":"Last""#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        links_of(&bytes),
        concat!(
            r#"<hyperlinks><hyperlink ref="B1" r:id="rId2"/><hyperlink ref="$A$1" r:id="rId3"/>"#,
            r#"<hyperlink ref="C1" r:id="rId4" future="kept"/>"#,
            r#"<hyperlink ref="A1" r:id="rId5" tooltip="Last"/></hyperlinks>"#,
            r#"<extLst><ext uri="{1}"><kept/></ext></extLst>"#,
        )
    );
    assert_eq!(
        relationships_of(&bytes),
        [
            link_rel("rId2", "https://example.com/2"),
            link_rel("rId3", "https://example.com/3"),
            link_rel("rId4", "https://example.com/4"),
            link_rel("rId5", "https://example.com/last"),
        ]
        .concat()
    );
}

#[test]
fn a_link_to_cells_follows_the_sheet_through_a_rename_and_a_move() {
    let input = linked(
        r#"<hyperlinks><hyperlink ref="A9" location="'My Data'!A1"/></hyperlinks>"#,
        "",
    );
    let lines = [
        OPEN,
        &link("A1", r#""target":{"sheet":"My Data","range":"B2:C3"}"#),
        r#"{"op":"renameSheet","sheet":"My Data","name":"_x0041_ it's & <new>"}"#,
        r#"{"op":"moveSheet","sheet":"Data","position":3}"#,
        r#"{"op":"renameSheet","sheet":"Data","name":"Moved"}"#,
        r#"{"op":"hyperlink","sheet":"Moved","range":"A2","target":{"sheet":"moved"},"tooltip":"_x0041_ & <b>"}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    // The link that the workbook had is not changed.
    assert_eq!(
        links_of(&bytes),
        concat!(
            r#"<hyperlinks><hyperlink ref="A9" location="'My Data'!A1"/>"#,
            r#"<hyperlink ref="A1" location="'_x005F_x0041_ it''s &amp; &lt;new&gt;'!B2:C3"/>"#,
            r#"<hyperlink ref="A2" location="Moved!A1" tooltip="_x005F_x0041_ &amp; &lt;b&gt;"/></hyperlinks>"#,
        )
    );
}

#[test]
fn a_link_is_kept_when_the_rows_are_replaced_and_asks_for_no_calculation() {
    let input = linked("", "");
    let replace = r#"{"op":"replaceRows","sheet":"Data","rows":[{"cells":[1]}]}"#;
    let before = link("A1", r#""definedName":"Own""#);
    let after = link("A2", r#""definedName":"Total""#);
    let (_, bytes) = written(&[OPEN, &before, replace, &after, SAVE], Some(&input));
    let links = r#"<hyperlinks><hyperlink ref="A1" location="Own"/><hyperlink ref="A2" location="Total"/></hyperlinks>"#;
    let sheet = part(&bytes, super::hyperlink_book::DATA);
    assert!(sheet.contains(links), "{sheet}");

    let (_, bytes) = written(&[OPEN, &before, SAVE], Some(&input));
    let book = part(&bytes, "xl/workbook.xml");
    assert!(!book.contains("calcPr"), "{book}");
}

#[test]
fn a_name_checked_when_the_op_is_applied_may_be_removed_after_it() {
    let input = linked("", "");
    let lines = [
        OPEN,
        &link("A1", r#""definedName":"Total""#),
        r#"{"op":"removeDefinedName","name":"Total"}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        links_of(&bytes),
        r#"<hyperlinks><hyperlink ref="A1" location="Total"/></hyperlinks>"#
    );
}

#[test]
fn a_sheet_that_is_deleted_takes_its_links_with_it() {
    let input = linked("", "");
    let lines = [
        OPEN,
        &link("A1", r#""url":"https://example.com/""#),
        r#"{"op":"hyperlink","sheet":"My Data","range":"A1","target":{"sheet":"My Data"}}"#,
        r#"{"op":"deleteSheet","sheet":"My Data"}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        links_of(&bytes),
        r#"<hyperlinks><hyperlink ref="A1" r:id="rId1"/></hyperlinks>"#
    );
    assert_eq!(zip_entry(&bytes, "xl/worksheets/sheet2.xml"), None);
}

#[test]
fn a_link_to_cells_that_replaces_the_only_link_to_a_url_leaves_no_relationship() {
    let input = linked(
        r#"<hyperlinks><hyperlink ref="A1" r:id="rId1"/></hyperlinks>"#,
        &link_rel("rId1", "https://example.com/1"),
    );
    let op = link("A1", r#""target":{"sheet":"Data","range":"Z9"}"#);
    let (_, bytes) = written(&[OPEN, &op, SAVE], Some(&input));
    assert_eq!(
        links_of(&bytes),
        r#"<hyperlinks><hyperlink ref="A1" location="Data!Z9"/></hyperlinks>"#
    );
    assert_eq!(relationships_of(&bytes), "");
}

#[test]
fn a_tooltip_and_a_fragment_that_read_as_the_id_of_the_link_pass_the_verification() {
    let op = link(
        "A1",
        r#""url":"https://example.com/#rId1","tooltip":"rId1""#,
    );
    let (_, bytes) = written(&[OPEN, &op, SAVE], Some(&linked("", "")));
    assert_eq!(
        links_of(&bytes),
        r#"<hyperlinks><hyperlink ref="A1" r:id="rId1" location="rId1" tooltip="rId1"/></hyperlinks>"#
    );
}

#[test]
fn a_link_and_a_table_on_a_sheet_that_writes_its_elements_with_r_are_read_back() {
    let (main, related) = (super::auto_filter::MAIN, super::auto_filter::R);
    let lines = [
        OPEN,
        &link("B9", r#""url":"https://example.com/""#),
        r#"{"op":"addTable","sheet":"Data","name":"T","at":"A1","columns":["a"]}"#,
        SAVE,
    ];
    let rows = |x: &str| {
        format!(
            r#"<{x}sheetData><{x}row r="1"><{x}c r="A1" t="inlineStr"><{x}is><{x}t>a</{x}t></{x}is></{x}c></{x}row></{x}sheetData>"#
        )
    };
    let id = |n: u8| format!(r#"xmlns:rel="{related}" rel:id="rId{n}""#);
    let saved = |data: &str| {
        let (_, bytes) = written(&lines, Some(&book(data, &rels(""))));
        part(&bytes, super::hyperlink_book::DATA)
    };

    let root = format!(r#"<r:worksheet xmlns:r="{main}">{}"#, rows("r:"));
    assert_eq!(
        saved(&format!("{root}</r:worksheet>")),
        format!(
            r#"{root}<r:hyperlinks><r:hyperlink ref="B9" {}/></r:hyperlinks><r:tableParts count="1"><r:tablePart {}/></r:tableParts></r:worksheet>"#,
            id(2),
            id(1),
        )
    );

    let root = format!(r#"<worksheet xmlns="{main}">{}"#, rows(""));
    let held = format!(
        r#"<r:hyperlinks xmlns:r="{main}"><r:hyperlink ref="C1" location="Total"/></r:hyperlinks><r:tableParts xmlns:r="{main}" count="0"/>"#
    );
    assert_eq!(
        saved(&format!("{root}{held}</worksheet>")),
        format!(
            r#"{root}<r:hyperlinks xmlns:r="{main}"><r:hyperlink ref="C1" location="Total"/><r:hyperlink ref="B9" {}/></r:hyperlinks><r:tableParts xmlns:r="{main}" count="1"><r:tablePart {}/></r:tableParts></worksheet>"#,
            id(2),
            id(1),
        )
    );
}

#[test]
fn a_relationship_that_something_else_of_the_sheet_names_stays_when_its_link_is_replaced() {
    let others = concat!(
        r#"<extLst><ext uri="{1}"><x:a xmlns:x="urn:x" n="1"><x:b r:embed="rId2"/></x:a></ext>"#,
        r#"<ext uri="{2}"><x:a xmlns:x="urn:x" xmlns:s="http://purl.oclc.org/ooxml/officeDocument/relationships" s:id="rId3"/></ext></extLst>"#,
    );
    let held: String = (1..=3)
        .map(|n| format!(r#"<hyperlink ref="A{n}" r:id="rId{n}"/>"#))
        .collect();
    let related = ["rId1", "rId2", "rId3"].map(|id| link_rel(id, "https://example.com/old"));
    let input = linked(
        &format!("<hyperlinks>{held}</hyperlinks>{others}"),
        &related.concat(),
    );
    let ops = ["A1", "A2", "A3"].map(|at| link(at, r#""definedName":"Total""#));
    let lines = [OPEN, &ops[0], &ops[1], &ops[2], SAVE];
    let (_, bytes) = written(&lines, Some(&input));
    let links: String = (1..=3)
        .map(|n| format!(r#"<hyperlink ref="A{n}" location="Total"/>"#))
        .collect();
    assert_eq!(
        links_of(&bytes),
        format!("<hyperlinks>{links}</hyperlinks>{others}")
    );
    assert_eq!(relationships_of(&bytes), related[1..].concat());
}

#[test]
fn a_url_of_each_scheme_passes_the_verification_of_the_workbook_written() {
    let urls = [
        "http://example.com/",
        "https://example.com/",
        "mailto:a@example.com",
        "HTTP://example.com/",
        "Https://example.com/",
        "MAILTO:a@example.com",
        "https://example.com/[a]|'(b)%20日本語",
    ];
    let mut lines = vec![OPEN.to_owned()];
    lines.extend((1..).zip(urls).map(|(row, url)| {
        let rest = format!(r#""url":"{url}""#);
        link(&format!("A{row}"), &rest)
    }));
    lines.push(SAVE.to_owned());
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    // `written` asserts that the session is `ok` with no diagnostic.
    let (_, bytes) = written(&lines, Some(&linked("", "")));
    let related: String = ((1..).zip(urls))
        .map(|(n, url)| link_rel(&format!("rId{n}"), &url.replace('\'', "&apos;")))
        .collect();
    assert_eq!(relationships_of(&bytes), related);
}

#[test]
fn an_element_inside_a_link_is_not_a_link_of_the_sheet() {
    let held = concat!(
        r#"<hyperlink ref="A1" location="Total"><extLst><ext uri="{1}">"#,
        r#"<hyperlink ref="C1"/></ext></extLst></hyperlink>"#,
    );
    let input = linked(
        &format!(
            r#"<hyperlinks>{held}<hyperlink ref="B1" location="Own"/><hyperlink ref="C1" location="Own"/></hyperlinks>"#
        ),
        "",
    );
    let op = link("B1", r#""definedName":"Total""#);
    let (_, bytes) = written(&[OPEN, &op, SAVE], Some(&input));
    assert_eq!(
        links_of(&bytes),
        format!(
            r#"<hyperlinks>{held}<hyperlink ref="C1" location="Own"/><hyperlink ref="B1" location="Total"/></hyperlinks>"#
        )
    );
}

#[test]
fn the_relationship_of_a_link_replaced_is_left_out_of_a_strict_workbook_too() {
    let held = |id: &str| format!(r#"<hyperlinks><hyperlink ref="A1" r:id="{id}"/></hyperlinks>"#);
    let input = linked(&held("rId1"), &link_rel("rId1", "https://example.com/old"));
    let op = link("A1", r#""url":"https://example.com/new""#);
    let (_, bytes) = written(&[OPEN, &op, SAVE], Some(&strict(&input)));
    let new = link_rel("rId2", "https://example.com/new");
    assert_eq!(
        part(&bytes, DATA_RELS),
        rels(&new.replace(LINK, &format!("{STRICT_R}/hyperlink")))
    );
    assert!(part(&bytes, super::hyperlink_book::DATA).contains(&held("rId2")));
}

#[test]
fn a_link_is_added_before_and_after_the_rows_of_a_sheet_and_changes_none() {
    let rows =
        |n: u8| format!(r#"{{"op":"rows","sheet":"Sheet1","rows":[{{"row":{n},"cells":["a"]}}]}}"#);
    let to = |range: &str| {
        format!(
            r#"{{"op":"hyperlink","sheet":"Sheet1","range":"{range}","target":{{"sheet":"Sheet1"}}}}"#
        )
    };
    let (second, third) = (rows(2), rows(3));
    let sheet = |lines: &[&str]| {
        let lines = [&[CREATE, ADD], lines, &[SAVE]].concat();
        part(&written(&lines, None).1, "xl/worksheets/sheet2.xml")
    };
    // `A1` is above the rows written, and `A2` and `A9` are not.
    let linked = sheet(&[&to("A9"), &second, &to("A2"), &to("A1"), &third]);
    let links: String = ["A1", "A2", "A9"]
        .map(|at| format!(r#"<hyperlink ref="{at}" location="Sheet1!A1"/>"#))
        .concat();
    let plain = sheet(&[&second, &third]);
    assert_eq!(
        linked.replace(&format!("<hyperlinks>{links}</hyperlinks>"), ""),
        plain
    );
    assert_ne!(linked, plain);
}

#[test]
fn rows_appended_move_no_link() {
    let held = r#"<hyperlink ref="A2" location="Total"/>"#;
    let input = linked(&format!("<hyperlinks>{held}</hyperlinks>"), "");
    let name = r#""definedName":"Own""#;
    let append = r#"{"op":"appendRows","sheet":"Data","rows":[{"cells":[1]},{"cells":[2]}]}"#;
    let lines = [OPEN, &link("A3", name), append, &link("A4", name), SAVE];
    let (_, bytes) = written(&lines, Some(&input));
    let sheet = part(&bytes, super::hyperlink_book::DATA);
    let (rows, after) = sheet.split_once("</sheetData>").unwrap();
    assert!(rows.contains(r#"<c r="A3"><v>2</v></c>"#), "{rows}");
    assert_eq!(
        after,
        format!(
            r#"<hyperlinks>{held}<hyperlink ref="A3" location="Own"/><hyperlink ref="A4" location="Own"/></hyperlinks></worksheet>"#
        )
    );
}

#[test]
fn a_link_does_not_count_its_sheet_toward_those_written_rows() {
    let names: Vec<String> = (1..=9).map(|n| format!("S{n}")).collect();
    let on =
        |op: &str, name: &str, keys: &str| format!(r#"{{"op":"{op}","sheet":"{name}",{keys}}}"#);
    let to = r#""range":"A1","target":{"sheet":"S1"}"#;
    let one = r#""rows":[{"cells":[1]}]"#;
    let empty = format!(
        r#"<worksheet xmlns="{}"><sheetData/></worksheet>"#,
        super::auto_filter::MAIN
    );
    let sheets: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), &*empty)).collect();
    let input = workbook_with(&sheets, None, ("", false));
    let adds = names
        .iter()
        .map(|name| format!(r#"{{"op":"addSheet","name":"{name}"}}"#));
    for (first, op, input) in [
        (
            [CREATE.to_owned()].into_iter().chain(adds).collect(),
            "rows",
            None,
        ),
        (vec![OPEN.to_owned()], "appendRows", Some(&*input)),
    ] {
        let mut lines: Vec<String> = first;
        // The sheets are at the most that are written rows, and all have a link.
        lines.extend(names.iter().map(|name| on("hyperlink", name, to)));
        lines.extend(names[..8].iter().map(|name| on(op, name, one)));
        lines.push(on(
            "hyperlink",
            "S9",
            r#""range":"A2","target":{"sheet":"S1"}"#,
        ));
        lines.push(SAVE.to_owned());
        written(&lines.iter().map(String::as_str).collect::<Vec<_>>(), input);
    }
}
