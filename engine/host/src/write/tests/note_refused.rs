//! What the `note` op refuses, end to end: the whole diagnostic of each refusal
//! when the op is applied, and the order in which they are checked.

use super::auto_filter::{OPEN, R, SAVE, found, written};
use super::hyperlink_book::{DATA_RELS, linked, part, strict};
use super::note_book::{
    FRAMES, LEGACY, TEXTS, both, both_rels, comment, comments, frames_rel, note, note_on, noted,
    texts_rel, vml,
};
use super::ops;
use crate::support::{played, rel_of, rels};
use serde_json::{Value, json};

const SHEET_RELS: &str = "/xl/worksheets/_rels/sheet1.xml.rels";
const TEXTS_PART: &str = "/xl/comments1.xml";
const FRAMES_PART: &str = "/xl/drawings/vmlDrawing1.vml";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The `op_refused` of the `note` op on line `line`.
fn refused(reason: &str, hint: &str, line: u64, pointer: &str) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": "note", "hint": hint},
        "location": {"line": line, "pointer": pointer},
    })
}

/// The last diagnostic of a session on `input` that is not `ok`: what stopped it,
/// after what was found in `input`.
fn last(lines: &[&str], input: &[u8]) -> Value {
    let (report, bytes) = played(&ops(lines), Some(input));
    assert!(bytes.is_none(), "{report}");
    let last = report["diagnostics"].as_array().unwrap().last().unwrap();
    json!({"code": last["code"], "args": last["args"], "location": last["location"]})
}

/// What a note on `B2` of the sheet `Data` of `input` is refused with.
fn refusal(input: &[u8]) -> Value {
    last(&[OPEN, &note("B2", "a", ""), SAVE], input)
}

/// The refusal of a sheet whose part `part` takes no note.
fn unsupported(part: &str) -> Value {
    refused("notes_unsupported", part, 2, "/sheet")
}

#[test]
fn the_sheet_the_workbook_and_its_parts_are_checked_in_this_order() {
    let missing = rel_of("rId9", &format!("{R}/image"), "gone.png");
    let thread = comments("<author>tc={0}</author>", &comment("B2", 0, "a"));
    let on = |sheet: &str| note_on(sheet, "B2", r#""text":"a""#);
    // Each input has the faults of those after it.
    let broken = noted(
        (LEGACY, &(both_rels() + &missing)),
        (Some(&thread), Some("<xml>")),
        &[],
    );
    let in_strict = strict(&broken);
    for (input, sheet, expected) in [
        (
            &in_strict,
            "Gone",
            refused("sheet_missing", "", 2, "/sheet"),
        ),
        (
            &in_strict,
            "Chart",
            refused("not_worksheet", "", 2, "/sheet"),
        ),
        (&in_strict, "Data", refused("note_in_strict", "", 2, "/op")),
        (
            &broken,
            "Data",
            refused("relationships_unknown", SHEET_RELS, 2, "/sheet"),
        ),
        (&both(&thread, "<xml>"), "Data", unsupported(FRAMES_PART)),
        (
            &both(&thread, "<xml/>"),
            "Data",
            refused("note_threaded", "", 2, "/at"),
        ),
    ] {
        assert_eq!(last(&[OPEN, &on(sheet), SAVE], input), expected, "{sheet}");
    }
}

#[test]
fn a_sheet_added_to_a_strict_workbook_takes_no_note() {
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let on_new = note_on("New", "B2", r#""text":"a""#);
    assert_eq!(
        found(&[OPEN, add, &on_new, SAVE], Some(&strict(&linked("", "")))),
        refused("note_in_strict", "", 3, "/op")
    );
}

#[test]
fn a_part_that_cannot_be_read_takes_no_note() {
    let texts = comments("", "");
    for frames in [
        // As Excel writes a line break in the caption of a form control.
        r#"<div><font face="Calibri">Go<br>on</font></div>"#,
        "<br>",
        "<a b='1' b='2'/>",
        "&nbsp;",
    ] {
        let input = both(&texts, &vml(frames));
        assert_eq!(refusal(&input), unsupported(FRAMES_PART), "{frames}");
    }
    let input = both(&texts, &vml("").replace("xml", "html"));
    assert_eq!(refusal(&input), unsupported(FRAMES_PART));
    for texts in [
        "",
        "<comments",
        "not xml",
        &texts.replace("</comments>", ""),
        &texts.replace("<commentList></commentList>", ""),
        &texts.replace("comments", "sst"),
        &texts.replace(
            "<authors></authors><commentList></commentList>",
            "<commentList></commentList><authors></authors>",
        ),
        &texts.replace(
            "<commentList></commentList>",
            &format!(r#"<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice Requires="x"><commentList/></mc:Choice></mc:AlternateContent>"#),
        ),
        &comments(
            "",
            &format!(r#"<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice Requires="x"><comment ref="A1" authorId="0"/></mc:Choice></mc:AlternateContent>"#),
        ),
    ] {
        let input = both(texts, "<xml/>");
        assert_eq!(refusal(&input), unsupported(TEXTS_PART), "{texts}");
    }
}

#[test]
fn relationships_that_name_no_one_part_of_the_sheet_take_no_note() {
    let texts = comments("", "");
    let drawing = "../drawings/vmlDrawing1.vml";
    let external = |kind: &str, id: &str| {
        format!(
            r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="https://example.com/" TargetMode="External"/>"#
        )
    };
    let hidden = format!(
        r#"<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice Requires="r">{LEGACY}</mc:Choice></mc:AlternateContent>"#
    );
    for (after, related, hint) in [
        // Two parts of texts, or one outside the package.
        (
            LEGACY,
            both_rels() + &texts_rel("rId3", "../comments1.xml"),
            SHEET_RELS,
        ),
        (
            LEGACY,
            frames_rel("rId1", drawing) + &external("comments", "rId2"),
            SHEET_RELS,
        ),
        // Frames that no relationship names, that are no VML part, or outside.
        (LEGACY, texts_rel("rId2", "../comments1.xml"), SHEET_RELS),
        (LEGACY, texts_rel("rId1", "../comments1.xml"), SHEET_RELS),
        (LEGACY, external("vmlDrawing", "rId1"), SHEET_RELS),
        (&LEGACY.repeat(2), both_rels(), SHEET_RELS),
        (&hidden, both_rels(), "/xl/worksheets/sheet1.xml"),
    ] {
        let input = noted((after, &related), (Some(&texts), Some("<xml/>")), &[]);
        assert_eq!(refusal(&input), unsupported(hint), "{after} {related}");
    }
}

#[test]
fn a_part_that_another_sheet_has_too_takes_no_note() {
    let texts = comments("", "");
    let second = "xl/worksheets/_rels/sheet2.xml.rels";
    for (related, hint) in [
        (texts_rel("rId1", "../comments1.xml"), TEXTS_PART),
        (
            frames_rel("rId1", "../drawings/vmlDrawing1.vml"),
            FRAMES_PART,
        ),
    ] {
        let input = noted(
            (LEGACY, &both_rels()),
            (Some(&texts), Some("<xml/>")),
            &[(second, "", &rels(&related))],
        );
        assert_eq!(refusal(&input), unsupported(hint));
    }
}

#[test]
fn a_sheet_with_no_number_left_for_its_frames_takes_no_note() {
    // The engine leaves 65,536 numbers after the last one.
    let most = u32::MAX - 65_536;
    let frames = |number: u64, key: &str| vml(&format!(r#"<v:shape {key}="_x0000_s{number}"/>"#));
    for key in ["id", "o:spid"] {
        let input = both(&comments("", ""), &frames(most.into(), key));
        let (_, bytes) = written(&[OPEN, &note("B2", "a", ""), SAVE], Some(&input));
        let added = format!(r#"id="_x0000_s{}""#, most + 1);
        assert!(part(&bytes, FRAMES).contains(&added));
        for number in [u64::from(most) + 1, u64::from(u32::MAX) + 1] {
            let input = both(&comments("", ""), &frames(number, key));
            assert_eq!(refusal(&input), unsupported(FRAMES_PART), "{number}");
        }
    }
}

#[test]
fn a_sheet_that_takes_no_note_is_found_at_its_first_note_and_takes_other_ops() {
    let input = both(&comments("", ""), "<xml>");
    let freeze = r#"{"op":"freezePanes","sheet":"Data","rows":1}"#;
    let (_, bytes) = written(&[OPEN, freeze, SAVE], Some(&input));
    assert_eq!(part(&bytes, FRAMES), "<xml>");
    let second = note("B3", "a", "");
    assert_eq!(
        found(
            &[OPEN, freeze, &note("B2", "a", ""), &second, SAVE],
            Some(&input)
        ),
        refused("notes_unsupported", FRAMES_PART, 3, "/sheet")
    );
}

#[test]
fn a_cell_with_a_threaded_comment_takes_no_note_and_the_others_do() {
    let texts = comments(
        "<author>Lee</author><author>tc={0}</author>",
        &(comment("B2", 1, "a") + &comment("B3", 0, "b") + &comment("B4", 7, "c")),
    );
    let input = both(&texts, "<xml/>");
    assert_eq!(
        found(
            &[
                OPEN,
                &note("B3", "a", ""),
                &note("B4", "a", ""),
                &note("B2", "a", ""),
                SAVE
            ],
            Some(&input)
        ),
        refused("note_threaded", "", 4, "/at")
    );
}

#[test]
fn a_cell_with_a_threaded_comment_takes_no_note_whichever_author_it_is_by() {
    let list = comment("B2", 0, "a") + &comment("B3", 1, "b") + &comment("B4", 2, "c");
    let authors = "<author>tc={0}</author><author>Lee</author><author>tc={1}</author>";
    let input = both(&comments(authors, &list), "<xml/>");
    for cell in ["B2", "B4"] {
        assert_eq!(
            found(
                &[OPEN, &note("B3", "a", ""), &note(cell, "a", ""), SAVE],
                Some(&input)
            ),
            refused("note_threaded", "", 3, "/at"),
            "{cell}"
        );
    }
}

#[test]
fn a_threaded_comment_is_refused_before_the_limits() {
    let texts = comments("<author>tc={0}</author>", &comment("XFD1", 0, "a"));
    let input = both(&texts, "<xml/>");
    let mut lines: Vec<String> = vec![OPEN.to_owned()];
    lines.extend((1..=65_536).map(|row| note(&format!("A{row}"), "a", "")));
    let refused_with = |last: String| {
        let all: Vec<&str> = lines
            .iter()
            .map(String::as_str)
            .chain([&*last, SAVE])
            .collect();
        found(&all, Some(&input))
    };
    assert_eq!(
        refused_with(note("XFD1", "a", "")),
        refused("note_threaded", "", 65_538, "/at")
    );
    let too_many = refused_with(note("XFC1", "a", ""));
    assert_eq!(too_many["args"]["reason"], "notes_too_many");
}

#[test]
fn a_strict_workbook_keeps_its_notes_through_other_ops() {
    let input = strict(&both(&comments("", &comment("B2", 0, "a")), "<xml/>"));
    let freeze = r#"{"op":"freezePanes","sheet":"Data","rows":1}"#;
    let (_, bytes) = written(&[OPEN, freeze, SAVE], Some(&input));
    for name in [TEXTS, FRAMES, DATA_RELS] {
        assert_eq!(part(&bytes, name), part(&input, name));
    }
}
