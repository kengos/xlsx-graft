//! The `note` op end to end on a sheet the workbook had: its parts are made or
//! added to, and every byte the op does not change is as it was.

use super::auto_filter::{MAIN, OPEN, R, SAVE, changed, written};
use super::hyperlink_book::{DATA, DATA_RELS, links_of, part, relationships_of};
use super::note_book::{
    FRAMES, LEGACY, TEXTS, TYPE, b2, both, both_rels, comment, comments, frame, frames_rel, map,
    new_comments, note, note_on, noted, texts_rel, vml,
};
use crate::support::{rel_of, rels, zip_entry};
use serde_json::json;

const KIM: &str = "<author>Kim</author>";
const LEE: &str = "<author>Lee</author>";
const HEADER: &str = "xl/drawings/vmlDrawing9.vml";
const DRAWING: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";

/// The workbook `input` with a note on `B2` of its sheet `Data`.
fn with_note(input: &[u8]) -> Vec<u8> {
    let (report, bytes) = written(&[OPEN, &note("B2", "new", "Kim"), SAVE], Some(input));
    assert_eq!(
        report["sheets"][0],
        json!({"name": "Data", "added": false, "firstRow": null, "lastRow": null, "rowsOp": null})
    );
    bytes
}

/// The picture of a header, in VML.
fn picture() -> String {
    vml(
        r##"<v:shape id="CH" o:spid="_x0000_s1025" type="#_x0000_t75"><v:imagedata o:relid="rId1"/></v:shape>"##,
    )
}

#[test]
fn a_sheet_with_no_notes_gets_both_parts() {
    let input = noted(("<pageMargins/>", ""), (None, None), &[]);
    let bytes = with_note(&input);
    assert_eq!(
        links_of(&bytes),
        r#"<pageMargins/><legacyDrawing r:id="rId2"/>"#
    );
    assert_eq!(
        relationships_of(&bytes),
        texts_rel("rId1", "../comments1.xml") + &frames_rel("rId2", "../drawings/vmlDrawing1.vml")
    );
    assert_eq!(
        part(&bytes, TEXTS),
        new_comments(KIM, &comment("B2", 0, "new"))
    );
    assert_eq!(part(&bytes, FRAMES), vml(&(map("1") + TYPE + &b2(1025))));
}

#[test]
fn the_picture_of_a_header_stays_beside_the_parts_made() {
    let header = frames_rel("rId1", "../drawings/vmlDrawing9.vml");
    let drawn = picture();
    let more = [(HEADER, DRAWING, drawn.as_str())];
    let after = r#"<legacyDrawingHF r:id="rId1"/>"#;
    let input = noted((after, &header), (None, None), &more);
    let bytes = with_note(&input);
    assert_eq!(
        links_of(&bytes),
        r#"<legacyDrawing r:id="rId3"/><legacyDrawingHF r:id="rId1"/>"#
    );
    assert_eq!(part(&bytes, HEADER), drawn);
    assert_eq!(part(&bytes, FRAMES), vml(&(map("1") + TYPE + &b2(1025))));

    // With the notes of the sheet beside it, only those are added to.
    let related = both_rels() + &frames_rel("rId5", "../drawings/vmlDrawing9.vml");
    let after = format!(r#"{LEGACY}<legacyDrawingHF r:id="rId5"/>"#);
    let texts = comments("<author>Lee</author>", &comment("A1", 0, "old"));
    let held = map("1") + TYPE + &frame(1025, "1, 15, 0, 2, 3, 15, 3, 16", (0, 0));
    let input = noted((&after, &related), (Some(&texts), Some(&vml(&held))), &more);
    let bytes = with_note(&input);
    assert_eq!(changed(&input, &bytes), [TEXTS, FRAMES]);
    let list = comment("A1", 0, "old") + &comment("B2", 1, "new");
    let authors = format!("<author>Lee</author>{KIM}");
    assert_eq!(part(&bytes, TEXTS), comments(&authors, &list));
    assert_eq!(part(&bytes, FRAMES), vml(&(held + &b2(1026))));
}

#[test]
fn the_form_controls_of_a_sheet_stay_in_the_part_the_frame_is_added_to() {
    let control = concat!(
        "\r\n <v:shapetype id=\"_x0000_t201\" coordsize='21600,21600' o:spt=\"201\"/>",
        r##"<v:shape id="Button_x0020_1" o:spid="_x0000_s1025" type="#_x0000_t201" o:button="t"><v:textbox><div>Go<br/>&#10;on</div></v:textbox>"##,
        r#"<x:ClientData ObjectType="Button"><x:Anchor>1, 2, 3, 4, 5, 6, 7, 8</x:Anchor><x:FmlaMacro>[0]!Run</x:FmlaMacro></x:ClientData></v:shape><!-- end -->"#,
    );
    let held = map("1") + control;
    let related = frames_rel("rId1", "../drawings/vmlDrawing1.vml");
    let input = noted((LEGACY, &related), (None, Some(&vml(&held))), &[]);
    let bytes = with_note(&input);
    assert_eq!(part(&bytes, DATA), part(&input, DATA));
    assert_eq!(
        part(&bytes, TEXTS),
        new_comments(KIM, &comment("B2", 0, "new"))
    );
    assert_eq!(part(&bytes, FRAMES), vml(&(held + TYPE + &b2(1026))));
    assert_eq!(
        relationships_of(&bytes),
        related + &texts_rel("rId2", "../comments1.xml")
    );
}

#[test]
fn a_sheet_with_texts_alone_gets_a_frame_for_the_note_added_alone() {
    let texts = comments("", &comment("A1", 0, "old"));
    let related = texts_rel("rId2", "../comments1.xml");
    let input = noted(("", &related), (Some(&texts), None), &[]);
    let bytes = with_note(&input);
    assert_eq!(links_of(&bytes), r#"<legacyDrawing r:id="rId1"/>"#);
    let list = comment("A1", 0, "old") + &comment("B2", 0, "new");
    assert_eq!(part(&bytes, TEXTS), comments(KIM, &list));
    assert_eq!(part(&bytes, FRAMES), vml(&(map("1") + TYPE + &b2(1025))));
}

#[test]
fn a_note_takes_the_place_of_the_one_of_the_cell_and_keeps_its_frame() {
    let old = r#"<comment ref="B2" authorId="0" shapeId="0"><text><r><rPr><b/></rPr><t>Lee:</t></r></text></comment>"#;
    let list = |b2: &str| format!("{}{b2}<!-- end -->", comment("C9", 0, "kept"));
    let held = vml(&(map("1") + TYPE + &frame(1025, "9, 9, 9, 9, 12, 9, 12, 9", (1, 1))));
    let input = both(&comments("<author>Lee</author>", &list(old)), &held);
    let bytes = with_note(&input);
    assert_eq!(changed(&input, &bytes), [TEXTS]);
    let authors = format!("<author>Lee</author>{KIM}");
    assert_eq!(
        part(&bytes, TEXTS),
        comments(&authors, &list(&comment("B2", 1, "new")))
    );

    // The second of two ops of a cell, and the first changes nothing.
    let lines = [
        OPEN,
        &note("B2", "first", "Nobody"),
        &note("B2", "new", "Kim"),
        SAVE,
    ];
    let (_, twice) = written(&lines, Some(&input));
    assert_eq!(part(&twice, TEXTS), part(&bytes, TEXTS));
}

#[test]
fn a_note_beside_a_threaded_comment_leaves_it_and_its_replies() {
    let thread = r#"<comment ref="A1" authorId="0" shapeId="0"><text><t>[Threaded comment]</t></text></comment>"#;
    let texts = comments("<author>tc={0-1}</author>", thread);
    let held = map("1") + TYPE + &frame(1025, "1, 15, 0, 2, 3, 15, 3, 16", (0, 0));
    let kind = "http://schemas.microsoft.com/office/2017/10/relationships/threadedComment";
    let related = both_rels() + &rel_of("rId3", kind, "../threadedComments/threadedComment1.xml");
    let replies = r#"<ThreadedComments xmlns="http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments"><threadedComment ref="A1" id="{0-1}"><text>Hi</text></threadedComment></ThreadedComments>"#;
    let name = "xl/threadedComments/threadedComment1.xml";
    let more = [(
        name,
        "application/vnd.ms-excel.threadedcomments+xml",
        replies,
    )];
    let parts = (Some(texts.as_str()), Some(&*vml(&held)));
    let input = noted((LEGACY, &related), parts, &more);
    let bytes = with_note(&input);
    assert_eq!(changed(&input, &bytes), [TEXTS, FRAMES]);
    let authors = format!("<author>tc={{0-1}}</author>{KIM}");
    let list = thread.to_owned() + &comment("B2", 1, "new");
    assert_eq!(part(&bytes, TEXTS), comments(&authors, &list));
    assert_eq!(part(&bytes, FRAMES), vml(&(held + &b2(1026))));
}

#[test]
fn a_note_goes_with_a_sheet_renamed_moved_or_deleted() {
    let input = noted(("", ""), (None, None), &[]);
    let lines = [
        OPEN,
        &note("B2", "new", "Kim"),
        r#"{"op":"renameSheet","sheet":"Data","name":"Sales"}"#,
        r#"{"op":"moveSheet","sheet":"Sales","position":2}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        part(&bytes, TEXTS),
        new_comments(KIM, &comment("B2", 0, "new"))
    );
    assert!(part(&bytes, DATA_RELS).contains("../comments1.xml"));

    // Those the workbook had go too.
    let texts = comments(LEE, &comment("A1", 0, "old"));
    let held = vml(&(map("1") + TYPE + &frame(1025, "1, 15, 0, 2, 3, 15, 3, 16", (0, 0))));
    for input in [input, both(&texts, &held)] {
        let lines = [
            OPEN,
            &note("B2", "new", "Kim"),
            r#"{"op":"setDefinedName","name":"Total","formula":"1"}"#,
            r#"{"op":"removeDefinedName","name":"Own","scope":"Data"}"#,
            r#"{"op":"removeDefinedName","name":"Other","scope":"My Data"}"#,
            r#"{"op":"deleteSheet","sheet":"Data"}"#,
            SAVE,
        ];
        let (_, bytes) = written(&lines, Some(&input));
        let types = part(&bytes, "[Content_Types].xml");
        for name in [TEXTS, FRAMES] {
            assert!(zip_entry(&bytes, name).is_none(), "{name}");
            assert!(!types.contains(name), "{types}");
        }
    }
}

#[test]
fn a_sheet_added_to_the_workbook_and_one_it_had_are_given_notes_in_one_session() {
    let texts = comments("", "");
    let input = both(&texts, &vml(&map("1")));
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let on_new = note_on("New", "B2", r#""text":"added","author":"Lee""#);
    let lines = [OPEN, add, &on_new, &note("B2", "new", "Kim"), SAVE];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(part(&bytes, TEXTS), comments(KIM, &comment("B2", 0, "new")));
    // The names of the parts of the sheet the workbook had are taken.
    assert_eq!(
        part(&bytes, "xl/comments2.xml"),
        new_comments("<author>Lee</author>", &comment("B2", 0, "added"))
    );
    assert_eq!(
        part(&bytes, "xl/drawings/vmlDrawing2.vml"),
        vml(&(map("1") + TYPE + &b2(1025)))
    );
}

#[test]
fn a_note_comes_before_or_after_the_ops_that_write_rows() {
    let note = note("B2", "new", "Kim");
    let replace = r#"{"op":"replaceRows","sheet":"Data","rows":[{"cells":["a"]}]}"#;
    let cell = r#"{"op":"cell","sheet":"Data","at":"B2","value":1}"#;
    let append = r#"{"op":"appendRows","sheet":"Data","rows":[{"cells":["a"]}]}"#;
    let input = noted(("", ""), (None, None), &[]);
    for lines in [
        vec![OPEN, &note, replace, SAVE],
        vec![OPEN, replace, &note, SAVE],
        vec![OPEN, &note, cell, append, SAVE],
        vec![OPEN, cell, append, &note, SAVE],
    ] {
        let (_, bytes) = written(&lines, Some(&input));
        assert_eq!(
            part(&bytes, TEXTS),
            new_comments(KIM, &comment("B2", 0, "new"))
        );
        let sheet = part(&bytes, DATA);
        let end = r#"</sheetData><legacyDrawing r:id="rId2"/></worksheet>"#;
        assert!(sheet.ends_with(end), "{sheet}");
    }
}

#[test]
fn rows_appended_or_replaced_move_no_note() {
    let texts = comments(LEE, &(comment("A1", 0, "one") + &comment("A3", 0, "three")));
    let authors = format!("{LEE}{KIM}");
    let held = map("1") + TYPE + &frame(1025, "1, 15, 0, 2, 3, 15, 3, 16", (0, 0));
    let input = both(&texts, &vml(&held));
    let rows = r#""rows":[{"cells":[1]},{"cells":[2]}]"#;
    for op in ["appendRows", "replaceRows"] {
        let write = format!(r#"{{"op":"{op}","sheet":"Data",{rows}}}"#);
        // No note is given: the two parts stay as they were. The workbook is asked
        // to calculate the formulas that read the rows.
        let (_, bytes) = written(&[OPEN, &write, SAVE], Some(&input));
        assert_eq!(changed(&input, &bytes), ["xl/workbook.xml", DATA], "{op}");
        // Beside one given, those the sheet had stay on their cells.
        let note = note("B2", "new", "Kim");
        for lines in [[&write, &note], [&note, &write]] {
            let lines = [OPEN, lines[0], lines[1], SAVE];
            let (_, bytes) = written(&lines, Some(&input));
            let list =
                comment("A1", 0, "one") + &comment("A3", 0, "three") + &comment("B2", 1, "new");
            assert_eq!(part(&bytes, TEXTS), comments(&authors, &list), "{op}");
            assert_eq!(part(&bytes, FRAMES), vml(&(held.clone() + &b2(1026))));
        }
    }
}

#[test]
fn a_comment_among_the_authors_is_no_note_of_the_cell() {
    // The schema has neither, and the engine keeps what it does not know.
    let odd = r#"<comment ref="B2"/><comment ref="B2"><text/></comment>"#;
    let input = both(&comments(&format!("{LEE}{odd}"), ""), &vml(&map("1")));
    let bytes = with_note(&input);
    assert_eq!(
        part(&bytes, TEXTS),
        comments(&format!("{LEE}{odd}{KIM}"), &comment("B2", 1, "new"))
    );
}

#[test]
fn two_sheets_the_workbook_had_are_given_notes_and_a_third_is_not() {
    let input = noted(("", ""), (None, None), &[]);
    let freeze = r#"{"op":"freezePanes","sheet":"Data","rows":1}"#;
    let on = |sheet: &str| note_on(sheet, "B2", &format!(r#""text":"{sheet}""#));
    let lines = [OPEN, freeze, &on("My Data"), &on("Odd[1]"), SAVE];
    let (_, bytes) = written(&lines, Some(&input));
    // What `freezePanes` alone makes of it.
    let (_, frozen) = written(&[OPEN, freeze, SAVE], Some(&input));
    let data = part(&bytes, DATA);
    assert_eq!(data, part(&frozen, DATA));
    assert!(!data.contains("legacyDrawing"), "{data}");
    let declaration = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";
    for (sheet, n, name) in [(2, 1, "My Data"), (3, 2, "Odd[1]")] {
        assert_eq!(
            part(&bytes, &format!("xl/worksheets/sheet{sheet}.xml")),
            format!(
                r#"<worksheet xmlns="{MAIN}"><sheetData/><legacyDrawing xmlns:r="{R}" r:id="rId2"/></worksheet>"#
            )
        );
        let related = texts_rel("rId1", &format!("../comments{n}.xml"))
            + &frames_rel("rId2", &format!("../drawings/vmlDrawing{n}.vml"));
        assert_eq!(
            part(
                &bytes,
                &format!("xl/worksheets/_rels/sheet{sheet}.xml.rels")
            ),
            declaration.to_owned() + &rels(&related)
        );
        assert_eq!(
            part(&bytes, &format!("xl/comments{n}.xml")),
            new_comments("<author></author>", &comment("B2", 0, name))
        );
    }
}
