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

/// A workbook whose sheet has `before` in front of its `sheetData`.
fn sheet(before: &str) -> Vec<u8> {
    let main = super::auto_filter::MAIN;
    book(
        &format!(r#"<worksheet xmlns="{main}">{before}<sheetData/></worksheet>"#),
        &rels(""),
    )
}

/// The anchor of the note on `cell` of the sheet of [`sheet`], after the op
/// `columnWidth` of `width` on all columns, when it is given.
fn anchor_on(before: &str, cell: &str, width: Option<&str>) -> String {
    let op = width.map(|width| {
        format!(r#"{{"op":"columnWidth","sheet":"Data","columns":"A:XFD","width":{width}}}"#)
    });
    let note = note(cell, "a", "");
    let mut lines = vec![OPEN, &note];
    lines.extend(op.as_deref());
    lines.push(SAVE);
    let (_, bytes) = written(&lines, Some(&sheet(before)));
    anchors(&bytes).concat()
}

#[test]
fn a_frame_is_as_wide_as_the_columns_the_worksheet_shows() {
    let anchor = |before: &str, cell: &str| anchor_on(before, cell, None);
    let narrow_columns =
        r#"<cols><col min="1" max="16384" width="1.4285" customWidth="1"/></cols>"#;
    assert_eq!(anchor(narrow_columns, "B2"), "3, 5, 0, 10, 16, 3, 4, 4");
    // A width that an op takes away is that of the sheet.
    assert_eq!(
        anchor_on(narrow_columns, "B2", Some("null")),
        "2, 15, 0, 10, 4, 15, 4, 4"
    );
    let hidden = r#"<cols><col min="2" max="16384" width="9" customWidth="1" hidden="1"/></cols>"#;
    assert_eq!(anchor(hidden, "A1"), "0, 0, 0, 2, 0, 63, 3, 16");
    let narrow = r#"<sheetFormatPr defaultColWidth="1.4285" defaultRowHeight="15"/>"#;
    assert_eq!(anchor(narrow, "B2"), "3, 5, 0, 10, 16, 3, 4, 4");
    let all = r#"<cols><col min="1" max="16384" hidden="1"/></cols>"#;
    assert_eq!(anchor(all, "B2"), "0, 0, 0, 10, 0, 0, 4, 4");
}

#[test]
fn a_hidden_column_has_no_width_whatever_an_op_gives_it() {
    for hidden in ["1", "true", " 1 "] {
        let col = format!(r#"<col min="3" max="6" width="9" customWidth="1" hidden="{hidden}"/>"#);
        let input = sheet(&format!("<cols>{col}</cols>"));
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

#[test]
fn a_hidden_column_has_no_width_whatever_its_own() {
    for width in ["300", "wide", "-1"] {
        let cols = format!(r#"<cols><col min="3" max="6" width="{width}" hidden="1"/></cols>"#);
        assert_eq!(
            anchor_on(&cols, "B2", None),
            "6, 15, 0, 10, 8, 15, 4, 4",
            "{width}"
        );
    }
}

#[test]
fn a_column_without_a_width_has_the_one_the_base_width_makes() {
    for (given, expected) in [
        // 80 pixels: 75 rounded up to a multiple of 8.
        (r#"baseColWidth="10""#, "2, 15, 0, 10, 3, 63, 4, 4"),
        // 8 pixels: 5 rounded up.
        (r#"baseColWidth="0""#, "3, 7, 0, 10, 19, 7, 4, 4"),
        // The default width wins, 10 pixels.
        (
            r#"baseColWidth="10" defaultColWidth="1.4285""#,
            "3, 5, 0, 10, 16, 3, 4, 4",
        ),
    ] {
        let format = format!(r#"<sheetFormatPr {given} defaultRowHeight="15"/>"#);
        assert_eq!(anchor_on(&format, "B2", None), expected, "{given}");
        // A width that an op takes away is the same one.
        let cols = r#"<cols><col min="1" max="16384" width="50" customWidth="1"/></cols>"#;
        let both = format!("{format}{cols}");
        assert_eq!(anchor_on(&both, "B2", Some("null")), expected, "{given}");
    }
}
