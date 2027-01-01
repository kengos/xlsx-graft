//! The limits on the notes of the `note` ops, end to end: each at the most it
//! takes, whose workbook the session then verifies, and one past it.

use super::auto_filter::{MAIN, OPEN, R, SAVE, found, written};
use super::existing_cells::workbook_with;
use super::hyperlink_book::part;
use super::note_book::{
    FRAMES, LEGACY, TEXTS, TYPE, both, both_rels, comment, comments, map, note, note_on, noted, vml,
};
use super::{ADD, CREATE, ops as session_of};
use crate::support::{played, rel_of};
use serde_json::{Value, json};

const MAX_NOTES: usize = 65_536;
const MAX_BYTES: usize = 15_728_640;

/// What a note takes whose text is `&` alone and has the most UTF-16 code units.
const LARGEST: usize = 160 + 5 * 32_767;

/// How many notes of [`LARGEST`] bytes are held at most, and the bytes left then.
const FULL: usize = MAX_BYTES / LARGEST;
const LEFT: usize = MAX_BYTES % LARGEST;

fn limit(reason: &str, op: &str, max: usize, line: usize) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": op, "hint": "", "max": max},
        "location": {"line": line, "pointer": "/op"},
    })
}

/// The op that adds a note to the row `row` of the sheet `sheet`.
fn added(sheet: &str, row: usize, text: &str) -> String {
    note_on(sheet, &format!("A{row}"), &format!(r#""text":"{text}""#))
}

/// [`FULL`] notes of [`LARGEST`] bytes on `Sheet1`.
fn full() -> Vec<String> {
    let text = "&".repeat(32_767);
    (1..=FULL).map(|row| added("Sheet1", row, &text)).collect()
}

/// A text with which a note takes `bytes` bytes.
fn taking(bytes: usize) -> String {
    let text = bytes - 160;
    "&".repeat(text / 5) + &"a".repeat(text % 5)
}

/// A `hyperlink` op on `B1` of `Sheet1` that takes `bytes` bytes.
fn link(bytes: usize) -> String {
    let url = format!("https://example.com/{}", "a".repeat(bytes - 160 - 20));
    format!(r#"{{"op":"hyperlink","sheet":"Sheet1","range":"B1","url":"{url}"}}"#)
}

/// The session `first`, `ops` and a `save`.
fn session<'a>(first: &[&'a str], ops: &'a [String]) -> Vec<&'a str> {
    let ops = ops.iter().map(String::as_str);
    first.iter().copied().chain(ops).chain([SAVE]).collect()
}

/// Notes on the first `count` cells of column A of the sheet `Data`.
fn on_data(count: usize) -> Vec<String> {
    (1..=count)
        .map(|row| note(&format!("A{row}"), "a", ""))
        .collect()
}

#[test]
fn a_session_adds_65_536_notes_and_no_more() {
    let mut ops: Vec<String> = (1..=MAX_NOTES)
        .map(|row| added("Sheet1", row, "a"))
        .collect();
    // A note in place of one is not one more.
    ops.push(added("Sheet1", 1, "b"));
    let (_, bytes) = written(&session(&[CREATE, ADD], &ops), None);
    assert_eq!(part(&bytes, TEXTS).matches("<comment ").count(), MAX_NOTES);
    let frames = part(&bytes, FRAMES);
    assert_eq!(frames.matches("<v:shape ").count(), MAX_NOTES);

    // The parts are larger than one that is read whole, and a session adds to them.
    assert!(frames.len() > 16 * 1024 * 1024, "{}", frames.len());
    let (replacing, new) = (
        added("Sheet1", 1, "c"),
        note_on("Sheet1", "B1", r#""text":"d""#),
    );
    let (_, again) = written(&[OPEN, &replacing, &new, SAVE], Some(&bytes));
    let texts = part(&again, TEXTS);
    assert_eq!(texts.matches("<comment ").count(), MAX_NOTES + 1);
    let old = frames.strip_suffix("</xml>").unwrap();
    let after = part(&again, FRAMES);
    // Not `assert_eq!`, which would print the whole part.
    let last = after.strip_prefix(old).expect("the frames the part had");
    assert!(
        last.starts_with(r#"<v:shape id="_x0000_s66561" "#),
        "{last}"
    );
    assert_eq!(last.matches("<v:shape ").count(), 1);

    ops.push(added("Sheet1", MAX_NOTES + 1, "a"));
    assert_eq!(
        found(&session(&[CREATE, ADD], &ops), None),
        limit("notes_too_many", "note", MAX_NOTES, MAX_NOTES + 4)
    );
    // Those of a sheet that was deleted are not counted.
    ops.pop();
    ops.extend([
        r#"{"op":"addSheet","name":"Other"}"#.to_owned(),
        r#"{"op":"deleteSheet","sheet":"Sheet1"}"#.to_owned(),
        added("Other", 1, "a"),
    ]);
    written(&session(&[CREATE, ADD], &ops), None);
}

#[test]
fn the_notes_and_the_links_of_a_session_take_15_mib_and_no_more() {
    let start = [CREATE, ADD];
    let filled =
        |more: &[String]| -> Vec<String> { full().into_iter().chain(more.to_vec()).collect() };
    let last = |bytes: usize| added("Sheet1", FULL + 1, &taking(bytes));
    let fits = [last(LEFT - 1_000), link(1_000)];
    let (_, bytes) = written(&session(&start, &filled(&fits)), None);
    let texts = part(&bytes, TEXTS);
    assert!(texts.len() < 16 * 1024 * 1024, "{}", texts.len());

    for (more, op) in [
        ([last(LEFT - 1_000), link(1_001)], "hyperlink"),
        ([link(1_000), last(LEFT - 999)], "note"),
    ] {
        assert_eq!(
            found(&session(&start, &filled(&more)), None),
            limit("held_text_too_large", op, MAX_BYTES, FULL + 4)
        );
    }

    // A note replaced is not counted, and neither are those of a sheet deleted.
    let mut ops = filled(&fits);
    ops.push(added("Sheet1", FULL + 1, &taking(LEFT - 1_001)));
    ops.push(link(1_001));
    written(&session(&start, &ops), None);
    ops.extend([
        r#"{"op":"addSheet","name":"Other"}"#.to_owned(),
        r#"{"op":"deleteSheet","sheet":"Sheet1"}"#.to_owned(),
        added("Other", 1, "a"),
    ]);
    written(&session(&start, &ops), None);
}

#[test]
fn the_texts_of_a_note_count_as_they_are_written() {
    let rest = r#""text":"_x0041_\r\n<é","author":"&_x0042_""#;
    // `_x005F_x0041_`, a line feed, `&lt;` and `é`, then `&amp;_x005F_x0042_`.
    let takes = 160 + 13 + 1 + 4 + 2 + 5 + 13;
    let ops = |left: usize| {
        let mut ops = full();
        ops.push(added("Sheet1", FULL + 1, &taking(LEFT - left)));
        ops.push(note_on("Sheet1", "B1", rest));
        ops
    };
    written(&session(&[CREATE, ADD], &ops(takes)), None);
    assert_eq!(
        found(&session(&[CREATE, ADD], &ops(takes - 1)), None),
        limit("held_text_too_large", "note", MAX_BYTES, FULL + 4)
    );
}

#[test]
fn a_note_is_taken_on_a_sheet_past_those_that_are_written_rows() {
    let mut ops: Vec<String> = Vec::new();
    for n in 1..=8 {
        ops.push(format!(r#"{{"op":"addSheet","name":"S{n}"}}"#));
        ops.push(format!(
            r#"{{"op":"rows","sheet":"S{n}","rows":[{{"cells":[1]}}]}}"#
        ));
    }
    ops.push(added("Sheet1", 1, "a"));
    let (report, _) = written(&session(&[CREATE, ADD], &ops), None);
    assert_eq!(report["sheets"][0]["firstRow"], Value::Null);
}

#[test]
fn the_idmap_names_the_groups_of_1_024_frames() {
    let frames_of = |first: &[&str], ops: &[String], input: Option<&[u8]>| {
        let (_, bytes) = written(&session(first, ops), input);
        part(&bytes, FRAMES)
    };
    for (count, groups) in [(1_023, "1"), (1_024, "1,2")] {
        let ops: Vec<String> = (1..=count).map(|row| added("Sheet1", row, "a")).collect();
        let frames = frames_of(&[CREATE, ADD], &ops, None);
        assert!(frames.starts_with(&vml(&(map(groups) + TYPE)).replace("</xml>", "")));
        assert!(frames.contains(&format!(r#"id="_x0000_s{}""#, 1_024 + count)));
    }
    // A sheet whose frames end their group, and one that names two.
    for (data, groups) in [("1", "1,2"), ("1,2", "1,2")] {
        let held = |data: &str| map(data) + TYPE + r#"<v:shape id="_x0000_s2047"/>"#;
        let input = both(&comments("", ""), &vml(&held(data)));
        let frames = frames_of(&[OPEN], &on_data(1), Some(&input));
        let start = vml(&held(groups)).replace("</xml>", "");
        assert!(frames.starts_with(&start), "{frames}");
        assert!(frames.contains(r#"id="_x0000_s2048""#), "{frames}");
    }
}

#[test]
fn a_note_past_both_limits_is_one_note_too_many_and_a_sheet_deleted_frees_both() {
    // The most notes, which take the most bytes: the sheet had none of them.
    const EACH: usize = MAX_BYTES / MAX_NOTES;
    const { assert!(EACH * MAX_NOTES == MAX_BYTES) };
    let input = noted(("", ""), (None, None), &[]);
    let text = taking(EACH);
    let mut ops: Vec<String> = (1..=MAX_NOTES)
        .map(|row| note(&format!("A{row}"), &text, ""))
        .collect();
    let largest = "&".repeat(32_767);
    ops.push(note("B1", &largest, ""));
    assert_eq!(
        found(&session(&[OPEN], &ops), Some(&input)),
        limit("notes_too_many", "note", MAX_NOTES, MAX_NOTES + 2)
    );
    ops.pop();
    // The workbook had the sheet `Data`.
    ops.push(r#"{"op":"deleteSheet","sheet":"Data"}"#.to_owned());
    ops.push(added("My Data", 1, &largest));
    let (_, bytes) = written(&session(&[OPEN], &ops), Some(&input));
    assert_eq!(part(&bytes, TEXTS).matches("<comment ").count(), 1);
}

#[test]
fn what_the_parts_of_a_sheet_refuse_comes_before_the_limits() {
    let thread = comments("<author>tc={0}</author>", &comment("B2", 0, "a"));
    let missing = rel_of("rId9", &format!("{R}/image"), "gone.png");
    let text = "&".repeat(32_767);
    // No byte is left for a note more.
    let mut ops: Vec<String> = (1..=FULL).map(|row| added("My Data", row, &text)).collect();
    ops.push(added("My Data", FULL + 1, &taking(LEFT)));
    ops.push(note("B2", "a", ""));
    let broken = noted(
        (LEGACY, &(both_rels() + &missing)),
        (Some(&thread), Some("<xml>")),
        &[],
    );
    let plain = comments("", "");
    for (input, reason, hint, pointer) in [
        (
            broken,
            "relationships_unknown",
            "/xl/worksheets/_rels/sheet1.xml.rels",
            "/sheet",
        ),
        (
            both(&thread, "<xml>"),
            "notes_unsupported",
            "/xl/drawings/vmlDrawing1.vml",
            "/sheet",
        ),
        (both(&thread, "<xml/>"), "note_threaded", "", "/at"),
        (both(&plain, "<xml/>"), "held_text_too_large", "", "/op"),
    ] {
        let (report, bytes) = played(&session_of(&session(&[OPEN], &ops)), Some(&input));
        assert!(bytes.is_none(), "{reason}");
        let last = report["diagnostics"].as_array().unwrap().last().unwrap();
        let mut args = json!({"reason": reason, "op": "note", "hint": hint});
        if reason == "held_text_too_large" {
            args["max"] = json!(MAX_BYTES);
        }
        assert_eq!(last["args"], args);
        assert_eq!(
            last["location"],
            json!({"line": FULL + 3, "pointer": pointer})
        );
    }
}

#[test]
fn a_note_does_not_count_its_sheet_toward_those_written_rows() {
    let names: Vec<String> = (1..=9).map(|n| format!("S{n}")).collect();
    let empty = format!(r#"<worksheet xmlns="{MAIN}"><sheetData/></worksheet>"#);
    let sheets: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), &*empty)).collect();
    let input = workbook_with(&sheets, None, ("", false));
    let adds = names
        .iter()
        .map(|name| format!(r#"{{"op":"addSheet","name":"{name}"}}"#));
    for (first, op, input) in [(CREATE, "rows", None), (OPEN, "appendRows", Some(&*input))] {
        let mut ops: Vec<String> = Vec::new();
        if input.is_none() {
            ops.extend(adds.clone());
        }
        // The sheets are at the most that are written rows, and all have a note.
        ops.extend(names.iter().map(|name| added(name, 1, "a")));
        ops.extend(
            names[..8].iter().map(|name| {
                format!(r#"{{"op":"{op}","sheet":"{name}","rows":[{{"cells":[1]}}]}}"#)
            }),
        );
        ops.push(added("S9", 2, "a"));
        written(&session(&[first], &ops), input);
    }
}
