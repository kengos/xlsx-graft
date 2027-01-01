//! The `note` op end to end through the public functions, on sheets the session
//! added: the whole worksheet, the whole parts of the notes and the whole result,
//! and what other ops change of them. The notes of a sheet the workbook had are in
//! `note_existing.rs`.

use super::auto_filter::{ADDED, R, SAVE, written};
use super::hyperlink_book::part;
use super::note_book::{TYPE, b2, comment, frame, map, new_comments, note_on, vml};
use super::{ADD, CREATE, DATES};
use crate::support::{rel_of, rels, zip_names};
use serde_json::json;

/// The note of the reference.
const EXAMPLE: &str = r#"{"op":"note","sheet":"Report","at":"B2","text":"Check this\nbefore you send it","author":"Kim"}"#;
const REPORT: &str = r#"{"op":"addSheet","name":"Report"}"#;

/// The Relationships part of a sheet whose notes are in the parts numbered `n`.
fn relationships(n: u32) -> String {
    let related = rel_of(
        "rId1",
        &format!("{R}/comments"),
        &format!("../comments{n}.xml"),
    ) + &rel_of(
        "rId2",
        &format!("{R}/vmlDrawing"),
        &format!("../drawings/vmlDrawing{n}.vml"),
    );
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n".to_owned() + &rels(&related)
}

#[test]
fn a_sheet_added_is_given_a_note_with_its_frame() {
    let (report, bytes) = written(&[CREATE, REPORT, EXAMPLE, DATES], None);
    assert_eq!(
        report["sheets"],
        json!([
            {"name": "Report", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
        ])
    );
    assert_eq!(
        part(&bytes, "xl/worksheets/sheet2.xml"),
        format!(
            r#"{ADDED}<dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/><sheetData/><legacyDrawing r:id="rId2"/></worksheet>"#
        )
    );
    assert_eq!(
        part(&bytes, "xl/worksheets/_rels/sheet2.xml.rels"),
        relationships(1)
    );
    assert_eq!(
        part(&bytes, "xl/comments1.xml"),
        new_comments(
            "<author>Kim</author>",
            &comment("B2", 0, "Check this\nbefore you send it")
        )
    );
    assert_eq!(
        part(&bytes, "xl/drawings/vmlDrawing1.vml"),
        vml(&(map("1") + TYPE + &b2(1025)))
    );
    let types = part(&bytes, "[Content_Types].xml");
    for (name, kind) in [
        (
            "comments1.xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml",
        ),
        (
            "drawings/vmlDrawing1.vml",
            "application/vnd.openxmlformats-officedocument.vmlDrawing",
        ),
    ] {
        let named = format!(r#"<Override PartName="/xl/{name}" ContentType="{kind}"/>"#);
        assert!(types.contains(&named), "{types}");
    }
    let book = part(&bytes, "xl/workbook.xml");
    assert!(!book.contains("fullCalcOnLoad"), "{book}");
}

#[test]
fn the_notes_of_two_sheets_are_in_parts_of_their_own() {
    let lines = [
        CREATE,
        ADD,
        REPORT,
        &note_on("Report", "B2", r#""text":"second""#),
        &note_on("sheet1", "B2", r#""text":"first","author":"Lee""#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, None);
    for (sheet, n, text, author) in [(3, 1, "second", ""), (2, 2, "first", "Lee")] {
        assert_eq!(
            part(
                &bytes,
                &format!("xl/worksheets/_rels/sheet{sheet}.xml.rels")
            ),
            relationships(n)
        );
        assert_eq!(
            part(&bytes, &format!("xl/comments{n}.xml")),
            new_comments(
                &format!("<author>{author}</author>"),
                &comment("B2", 0, text)
            )
        );
        // The numbers of the frames start anew in each part.
        assert_eq!(
            part(&bytes, &format!("xl/drawings/vmlDrawing{n}.vml")),
            vml(&(map("1") + TYPE + &b2(1025)))
        );
    }
}

#[test]
fn the_notes_are_in_the_order_of_their_cells_and_the_authors_in_that_of_the_ops() {
    let lines = [
        CREATE,
        ADD,
        &note_on("Sheet1", "B3", r#""text":"third","author":"Lee""#),
        &note_on(
            "Sheet1",
            "C2",
            r#""text":"a_x0041_ <&\r\nb\rc ","author":"Kim & _x0041_""#,
        ),
        &note_on("Sheet1", "B2", r#""text":"replaced","author":"Nobody""#),
        &note_on("Sheet1", "B2", r#""text":"first","author":"Lee""#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, None);
    let texts = [
        comment("B2", 0, "first"),
        comment("C2", 1, "a_x005F_x0041_ &lt;&amp;\nb\nc "),
        comment("B3", 0, "third"),
    ];
    // The note that was replaced leaves no author.
    let authors = "<author>Lee</author><author>Kim &amp; _x005F_x0041_</author>";
    assert_eq!(
        part(&bytes, "xl/comments1.xml"),
        new_comments(authors, &texts.concat())
    );
    let frames = [
        b2(1025),
        frame(1026, "3, 15, 0, 10, 5, 15, 4, 4", (1, 2)),
        frame(1027, "2, 15, 1, 10, 4, 15, 5, 4", (2, 1)),
    ];
    assert_eq!(
        part(&bytes, "xl/drawings/vmlDrawing1.vml"),
        vml(&(map("1") + TYPE + &frames.concat()))
    );
}

#[test]
fn a_note_goes_with_its_sheet() {
    let lines = [
        CREATE,
        ADD,
        REPORT,
        &note_on("Sheet1", "B2", r#""text":"gone""#),
        EXAMPLE,
        r#"{"op":"renameSheet","sheet":"Report","name":"Sales"}"#,
        r#"{"op":"moveSheet","sheet":"Sales","position":1}"#,
        r#"{"op":"deleteSheet","sheet":"Sheet1"}"#,
        &note_on("Sales", "B3", r#""text":"b","author":"Kim""#),
        SAVE,
    ];
    let (report, bytes) = written(&lines, None);
    assert_eq!(report["sheets"][0]["name"], "Sales");
    let texts = comment("B2", 0, "Check this\nbefore you send it") + &comment("B3", 0, "b");
    assert_eq!(
        part(&bytes, "xl/comments1.xml"),
        new_comments("<author>Kim</author>", &texts)
    );
    let names = zip_names(&bytes);
    let of_notes = |name: &&String| name.contains("comments") || name.contains("vmlDrawing");
    assert_eq!(names.iter().filter(of_notes).count(), 2, "{names:?}");
}

#[test]
fn a_note_comes_before_or_after_the_rows_and_beside_a_link_and_a_table() {
    let rows = r#"{"op":"rows","sheet":"Report","rows":[{"cells":["a"]},{"cells":["b"]}]}"#;
    let link = r#"{"op":"hyperlink","sheet":"Report","range":"B2","url":"https://example.com/"}"#;
    let table = r#"{"op":"addTable","sheet":"Report","name":"T","at":"J3","columns":["x"]}"#;
    let later = note_on("Report", "A1", r#""text":"b","author":"Kim""#);
    let (report, bytes) = written(
        &[CREATE, REPORT, EXAMPLE, rows, link, table, &later, SAVE],
        None,
    );
    assert_eq!(report["sheets"][0]["lastRow"], 3);
    let sheet = part(&bytes, "xl/worksheets/sheet2.xml");
    let end = concat!(
        r#"<hyperlinks><hyperlink ref="B2" r:id="rId2"/></hyperlinks>"#,
        r#"<legacyDrawing r:id="rId4"/><tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>"#,
    );
    assert!(sheet.ends_with(end), "{sheet}");
    assert!(sheet.contains(r#"<c r="A1""#), "{sheet}");
}
