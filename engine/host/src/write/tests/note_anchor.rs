//! Where the frame of a note is, end to end: each row of the table of the design,
//! with the widths the ops and the worksheet give.

use super::auto_filter::{OPEN, SAVE, written};
use super::hyperlink_book::{book, part};
use super::note_book::{FRAMES, note, note_on};
use super::{ADD, CREATE};
use crate::support::rels;

/// The `x:Anchor` of each frame of the part of the frames of `bytes`.
fn anchors(bytes: &[u8]) -> Vec<String> {
    let frames = part(bytes, FRAMES);
    let after = frames.split("<x:Anchor>").skip(1);
    after
        .map(|text| text.split("</x:Anchor>").next().unwrap().to_owned())
        .collect()
}

/// The anchor of the note on `cell` of a sheet whose widths the ops `widths` give.
fn anchor(widths: &[(&str, &str)], cell: &str) -> String {
    let widths: Vec<String> = (widths.iter())
        .map(|(columns, width)| {
            format!(
                r#"{{"op":"columnWidth","sheet":"Sheet1","columns":"{columns}","width":{width}}}"#
            )
        })
        .collect();
    let note = note_on("Sheet1", cell, r#""text":"a""#);
    let mut lines = vec![CREATE, ADD, &note];
    lines.extend(widths.iter().map(String::as_str));
    lines.push(SAVE);
    let (_, bytes) = written(&lines, None);
    anchors(&bytes).concat()
}

#[test]
fn a_frame_is_beside_its_cell_and_inside_the_sheet() {
    for (cell, expected) in [
        ("B2", "2, 15, 0, 10, 4, 15, 4, 4"),
        ("B1", "2, 15, 0, 2, 4, 15, 3, 16"),
        ("B1048576", "2, 15, 1048571, 10, 4, 15, 1048575, 4"),
        ("XFD5", "16380, 49, 3, 10, 16382, 49, 7, 4"),
    ] {
        assert_eq!(anchor(&[], cell), expected, "{cell}");
    }
}

#[test]
fn a_frame_keeps_its_width_over_the_widths_the_ops_give() {
    // A width of 1.4285 characters is 10 pixels, and one of 11.2857 is 79.
    assert_eq!(
        anchor(&[("A:XFD", "1.4285")], "B2"),
        "3, 5, 0, 10, 16, 3, 4, 4"
    );
    assert_eq!(
        anchor(&[("XFD", "11.2857")], "XFB5"),
        "16378, 49, 3, 10, 16380, 49, 7, 4"
    );
}

#[test]
fn a_frame_is_as_wide_as_the_columns_the_worksheet_shows() {
    let sheet = |before: &str| {
        let main = super::auto_filter::MAIN;
        book(
            &format!(r#"<worksheet xmlns="{main}">{before}<sheetData/></worksheet>"#),
            &rels(""),
        )
    };
    let anchor = |before: &str, cell: &str| {
        let (_, bytes) = written(&[OPEN, &note(cell, "a", ""), SAVE], Some(&sheet(before)));
        anchors(&bytes).concat()
    };
    // A width that an op takes away is that of the sheet.
    let narrow_columns =
        r#"<cols><col min="1" max="16384" width="1.4285" customWidth="1"/></cols>"#;
    assert_eq!(anchor(narrow_columns, "B2"), "3, 5, 0, 10, 16, 3, 4, 4");
    let reset = r#"{"op":"columnWidth","sheet":"Data","columns":"A:XFD","width":null}"#;
    let lines = [OPEN, &note("B2", "a", ""), reset, SAVE];
    let (_, bytes) = written(&lines, Some(&sheet(narrow_columns)));
    assert_eq!(anchors(&bytes), ["2, 15, 0, 10, 4, 15, 4, 4"]);
    let hidden = r#"<cols><col min="2" max="16384" width="9" customWidth="1" hidden="1"/></cols>"#;
    assert_eq!(anchor(hidden, "A1"), "0, 0, 0, 2, 0, 63, 3, 16");
    let narrow = r#"<sheetFormatPr defaultColWidth="1.4285" defaultRowHeight="15"/>"#;
    assert_eq!(anchor(narrow, "B2"), "3, 5, 0, 10, 16, 3, 4, 4");
    let all = r#"<cols><col min="1" max="16384" hidden="1"/></cols>"#;
    assert_eq!(anchor(all, "B2"), "0, 0, 0, 10, 0, 0, 4, 4");
}

#[test]
fn a_hidden_column_has_no_width_whatever_an_op_gives_it() {
    let main = super::auto_filter::MAIN;
    for hidden in ["1", "true", " 1 "] {
        let col = format!(r#"<col min="3" max="6" width="9" customWidth="1" hidden="{hidden}"/>"#);
        let sheet =
            format!(r#"<worksheet xmlns="{main}"><cols>{col}</cols><sheetData/></worksheet>"#);
        let input = book(&sheet, &rels(""));
        for width in ["20", "null"] {
            let op =
                format!(r#"{{"op":"columnWidth","sheet":"Data","columns":"C:F","width":{width}}}"#);
            let (_, bytes) = written(&[OPEN, &op, &note("B2", "a", ""), SAVE], Some(&input));
            assert_eq!(
                anchors(&bytes),
                ["6, 15, 0, 10, 8, 15, 4, 4"],
                "hidden={hidden:?} width={width}"
            );
            // The op leaves the columns hidden.
            let hidden = format!(r#"hidden="{hidden}""#);
            assert!(part(&bytes, "xl/worksheets/sheet1.xml").contains(&hidden));
        }
    }
}
