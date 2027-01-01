//! The limits on the notes of the `note` ops, end to end: each at the most it
//! takes, whose workbook the session then verifies, and one past it.

use super::auto_filter::{OPEN, SAVE, found, written};
use super::hyperlink_book::part;
use super::note_book::{FRAMES, TEXTS, TYPE, both, comments, map, note, note_on, vml};
use super::{ADD, CREATE};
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
    assert_eq!(part(&bytes, FRAMES).matches("<v:shape ").count(), MAX_NOTES);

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
