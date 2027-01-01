//! `notes`, `NoteParts` and `set_legacy_drawing` together: the two parts written
//! for a sheet that has none of them, or one, or both, what of them stays as it
//! was, and the parts a note cannot be added to.

use super::wrapped::MC;
use super::{NS, Output, R, SHEET, at, finish, package, part, zip};
use crate::notes::{Note, NotesError};
use crate::sheet::SheetEdit;
use crate::structure::StructureEdit;
use crate::{PackageEdit, WriteError, WriteLimits};
use xlsx_graft_diagnostics::Diagnostics;

const COMMENTS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";
const DRAWING: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";

pub(super) const V: &str = "urn:schemas-microsoft-com:vml";
pub(super) const O: &str = "urn:schemas-microsoft-com:office:office";
pub(super) const X: &str = "urn:schemas-microsoft-com:office:excel";

pub(super) const TEXTS_PART: &str = "/xl/comments1.xml";
pub(super) const FRAMES_PART: &str = "/xl/drawings/vmlDrawing1.vml";
pub(super) const RELS: &str = "/xl/worksheets/_rels/sheet1.xml.rels";

pub(super) fn note(cell: &str, text: &str, author: &str) -> Note {
    Note {
        cell: at(cell),
        text: text.to_owned(),
        author: author.to_owned(),
    }
}

/// A relationship of the sheet, `id`, of the type that ends with `kind`.
fn rel(id: &str, kind: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{target}"/>"#)
}

/// A workbook whose first sheet has `drawing` after its `sheetData`, the
/// relationships `rels` and the parts of the texts and the frames given.
pub(super) fn book(
    drawing: &str,
    rels: &str,
    (texts, frames): (Option<&str>, Option<&str>),
) -> Vec<u8> {
    let sheet =
        format!(r#"<worksheet xmlns="{NS}" xmlns:r="{R}"><sheetData/>{drawing}</worksheet>"#);
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
    );
    let mut parts = vec![(&RELS[1..], "", rels.as_str())];
    parts.extend(texts.map(|text| (&TEXTS_PART[1..], COMMENTS, text)));
    parts.extend(frames.map(|text| (&FRAMES_PART[1..], DRAWING, text)));
    zip(&[&sheet, &super::sheet("<sheetData/>")], &parts)
}

/// The `legacyDrawing` of the sheets of [`both`].
pub(super) const LEGACY: &str = r#"<legacyDrawing r:id="rId1"/>"#;

/// The relationships to both parts.
pub(super) fn rels() -> String {
    let frames = rel("rId1", "vmlDrawing", "../drawings/vmlDrawing1.vml");
    frames + &rel("rId2", "comments", "../comments1.xml")
}

/// A workbook whose first sheet has both parts.
pub(super) fn both(texts: &str, frames: &str) -> Vec<u8> {
    book(LEGACY, &rels(), (Some(texts), Some(frames)))
}

/// A `comments` of `authors` and `list`.
fn comments(authors: &str, list: &str) -> String {
    format!(
        r#"<comments xmlns="{NS}"><authors>{authors}</authors><commentList>{list}</commentList></comments>"#
    )
}

/// The `xml` of a VML part that holds `body`.
fn vml(body: &str) -> String {
    format!(r#"<xml xmlns:v="{V}" xmlns:o="{O}" xmlns:x="{X}">{body}</xml>"#)
}

/// The `v:shapetype` written.
const TYPE: &str = r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#;

/// The `v:shape` written, its number, its `x:Anchor`, and its row and column.
fn shape(number: u32, anchor: &str, (row, column): (u32, u32)) -> String {
    format!(
        r##"<v:shape id="_x0000_s{number}" type="#_x0000_t202" style="position:absolute;visibility:hidden" fillcolor="#ffffe1" o:insetmode="auto"><v:fill color2="#ffffe1"/><v:shadow on="t" color="black" obscured="t"/><v:path o:connecttype="none"/><v:textbox style="mso-direction-alt:auto"><div style="text-align:left"></div></v:textbox><x:ClientData ObjectType="Note"><x:MoveWithCells/><x:SizeWithCells/><x:Anchor>{anchor}</x:Anchor><x:AutoFill>False</x:AutoFill><x:Row>{row}</x:Row><x:Column>{column}</x:Column></x:ClientData></v:shape>"##
    )
}

/// The shape of a note on `B2`.
fn b2(number: u32) -> String {
    shape(number, "2, 15, 0, 10, 4, 15, 4, 4", (1, 1))
}

/// The `comment` written.
fn text(cell: &str, author: u32, text: &str) -> String {
    format!(
        r#"<comment ref="{cell}" authorId="{author}"><text><t xml:space="preserve">{text}</t></text></comment>"#
    )
}

/// The workbook `bytes` with `notes` on its first sheet, or the error of reading
/// those it has.
pub(super) fn noted(bytes: Vec<u8>, notes: Vec<Note>) -> Result<Output, NotesError> {
    let mut package = package(bytes);
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let structure = StructureEdit::open(&mut package, &limits, &mut diagnostics);
    let structure = structure.unwrap().unwrap();
    let sheet = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics);
    let mut sheet = sheet.unwrap().unwrap();
    let had = sheet.notes(&mut package)?;
    let columns = sheet.column_spans(&mut package).unwrap();
    let mut parts = structure.note_parts();
    let mut edit = PackageEdit::new(package);
    structure.apply(&mut edit).unwrap();
    let id = parts.add(&mut edit, &part(SHEET), had, notes, &columns);
    if let Some(id) = id.unwrap() {
        sheet.set_legacy_drawing(id);
    }
    sheet.apply(&mut edit).unwrap();
    assert!(diagnostics.records().is_empty());
    Ok(finish(edit))
}

/// The part that says that `bytes` takes no note.
fn unsupported(bytes: Vec<u8>) -> String {
    match noted(bytes, vec![note("B2", "a", "")]).err() {
        Some(NotesError::Unsupported { part }) => part.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_sheet_with_neither_part_gets_both() {
    let notes = vec![
        note("B3", "late", "Lee"),
        note("C2", "a_x0041_ <&>\"\n ", "Kim & Co"),
        note("B2", "", "Lee"),
    ];
    let got = noted(book("<pageMargins/>", "", (None, None)), notes).unwrap();
    let texts = [
        text("B2", 0, ""),
        text("C2", 1, "a_x005F_x0041_ &lt;&amp;&gt;\"\n "),
        text("B3", 0, "late"),
    ];
    let list = comments(
        "<author>Lee</author><author>Kim &amp; Co</author>",
        &texts.concat(),
    );
    assert_eq!(
        got.part(TEXTS_PART),
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{list}")
    );
    let shapes = [
        r#"<o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="1"/></o:shapelayout>"#,
        TYPE,
        &b2(1025),
        &shape(1026, "3, 15, 0, 10, 5, 15, 4, 4", (1, 2)),
        &shape(1027, "2, 15, 1, 10, 4, 15, 5, 4", (2, 1)),
    ];
    assert_eq!(got.part(FRAMES_PART), vml(&shapes.concat()));
    let sheet = got.sheet();
    assert!(
        sheet.contains(r#"<pageMargins/><legacyDrawing r:id="rId2"/>"#),
        "{sheet}"
    );
    let rels = got.part(RELS);
    assert!(rels.contains(&rel("rId1", "comments", "../comments1.xml")));
    let frames = "../drawings/vmlDrawing1.vml";
    assert!(rels.contains(&rel("rId2", "vmlDrawing", frames)));
}

#[test]
fn no_note_changes_nothing() {
    let bytes = book("", "", (None, None));
    let got = noted(bytes.clone(), Vec::new()).unwrap();
    assert_eq!(got.sheet(), Output { bytes }.sheet());
    assert!(!got.part(RELS).contains("comments"));
}

#[test]
fn notes_are_added_after_those_of_the_part() {
    let held = concat!(
        "\n <!--c--><x:comment xmlns:x='{NS}' ref='A1' authorId='0' shapeId=\"0\"><x:text/></x:comment>",
        r#"<comment ref="A2" authorId="7"/><comment authorId="0"/><comment ref="D1:E2" authorId="0"/><y/>"#
    );
    let held = held.replace("{NS}", NS);
    let authors = "<author>Lee</author><!--a--><author/>";
    let shapes = format!("\n{TYPE}<!--s--><v:shape id='_x0000_s1030'><br/></v:shape>\n");
    let got = noted(
        both(&comments(authors, &held), &vml(&shapes)),
        vec![note("B2", "a", "Lee"), note("D1", "b", "Lee")],
    )
    .unwrap();
    let list = format!("{held}{}{}", text("D1", 2, "b"), text("B2", 2, "a"));
    let authors = format!("{authors}<author>Lee</author>");
    assert_eq!(got.part(TEXTS_PART), comments(&authors, &list));
    let added = shape(1031, "4, 15, 0, 2, 6, 15, 3, 16", (0, 3)) + &b2(1032);
    assert_eq!(got.part(FRAMES_PART), vml(&format!("{shapes}{added}")));
    assert!(got.sheet().contains(&format!("<sheetData/>{LEGACY}</")));
}

#[test]
fn a_note_takes_the_place_of_the_text_of_its_cell() {
    let old = r#"<comment ref="B2" authorId="0" shapeId="0" xmlns:xr="urn:x" xr:uid="{1}"><text><r><t>old</t></r></text><commentPr/></comment>"#;
    let other = r#"<comment ref="A1" authorId="0"><text><t>kept</t></text></comment>"#;
    let twice = r#"<comment ref="B2" authorId="0"/>"#;
    let list = format!("{old}{other}{twice}<!--end-->");
    let frames = vml(&format!("{TYPE}{}", b2(1025)));
    let bytes = both(&comments("<author>Lee</author>", &list), &frames);
    let got = noted(bytes, vec![note("B2", "new", "Kim")]).unwrap();
    let list = format!("{}{other}<!--end-->", text("B2", 1, "new"));
    assert_eq!(
        got.part(TEXTS_PART),
        comments("<author>Lee</author><author>Kim</author>", &list)
    );
    // The frame is left as it is: the part is not written again.
    assert!(got.holds(&frames));
    // No frame is added for it, also when the sheet has none.
    let rels = rel("rId2", "comments", "../comments1.xml");
    let bytes = book("", &rels, (Some(&comments("", twice)), None));
    let got = noted(bytes, vec![note("B2", "new", "")]).unwrap();
    assert!(!got.sheet().contains("legacyDrawing"));
}

#[test]
fn a_part_with_prefixes_gets_elements_with_them() {
    let root = |authors: &str, list: &str| {
        format!(
            r#"<a:comments xmlns:a="{NS}" xmlns:b="{NS}"><a:authors>{authors}</a:authors><b:commentList>{list}</b:commentList></a:comments>"#
        )
    };
    let frames = |body: &str| {
        format!(r#"<xml xmlns:w="{V}" xmlns:v="urn:v" xmlns:o="{O}" xmlns:x="{X}">{body}</xml>"#)
    };
    let held = r#"<w:shapetype id="_x0000_t202"/><w:shape id="_x0000_s2000"/>"#;
    let got = noted(
        both(&root("", ""), &frames(held)),
        vec![note("B2", "a", "")],
    )
    .unwrap();
    assert_eq!(
        got.part(TEXTS_PART),
        root(
            "<a:author></a:author>",
            r#"<b:comment ref="B2" authorId="0"><b:text><b:t xml:space="preserve">a</b:t></b:text></b:comment>"#
        )
    );
    // `v` is another namespace there: the shape declares its own.
    let declared = format!(r#"<v:shape xmlns:v="{V}" xmlns:o="{O}" xmlns:x="{X}" id="#);
    let added = b2(2001).replace("<v:shape id=", &declared);
    assert_eq!(got.part(FRAMES_PART), frames(&format!("{held}{added}")));
}

#[test]
fn elements_with_no_end_tag_get_one() {
    let texts = format!(r#"<comments xmlns="{NS}"><authors/><commentList /></comments>"#);
    let got = noted(both(&texts, "<xml/>"), vec![note("B2", "a", "")]).unwrap();
    assert_eq!(
        got.part(TEXTS_PART),
        comments("<author></author>", &text("B2", 0, "a"))
            .replace("<commentList>", "<commentList >")
    );
    let declared = format!(r#" xmlns:v="{V}" xmlns:o="{O}" xmlns:x="{X}" id="#);
    let added = format!("{TYPE}{}", b2(1025))
        .replace("<v:shapetype id=", &format!("<v:shapetype{declared}"))
        .replace("<v:shape id=", &format!("<v:shape{declared}"));
    assert_eq!(got.part(FRAMES_PART), format!("<xml>{added}</xml>"));
}

#[test]
fn a_part_with_form_controls_alone_gets_the_frames_too() {
    let map = |data: &str| {
        format!(
            r#"<o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="{data}"/></o:shapelayout>"#
        )
    };
    let button = r##"<v:shape id="Button_x0020_1" o:spid="_x0000_s1025" type="#_x0000_t201" o:button="t"><v:textbox><div>Go</div></v:textbox><x:ClientData ObjectType="Button"><x:Anchor>1, 2, 3, 4, 5, 6, 7, 8</x:Anchor></x:ClientData></v:shape>"##;
    let held = |data: &str| format!("{}{button}", map(data));
    let rels = rel("rId1", "vmlDrawing", "../drawings/vmlDrawing1.vml");
    let bytes = book(LEGACY, &rels, (None, Some(&vml(&held("1")))));
    let got = noted(bytes, vec![note("B2", "a", "")]).unwrap();
    let frames = format!("{}{TYPE}{}", held("1"), b2(1026));
    assert_eq!(got.part(FRAMES_PART), vml(&frames));
    assert!(got.part(TEXTS_PART).contains(r#"ref="B2""#));
    assert!(got.sheet().contains(&format!("<sheetData/>{LEGACY}</")));
}

#[test]
fn the_picture_of_a_header_is_not_the_part_of_the_frames() {
    let rels = rel("rId1", "vmlDrawing", "../drawings/vmlDrawing1.vml");
    let header = r#"<legacyDrawingHF r:id="rId1"/>"#;
    let picture = vml(r#"<v:shape id="CH" o:spid="_x0000_s1025"/>"#);
    let got = noted(
        book(header, &rels, (None, Some(&picture))),
        vec![note("B2", "a", "")],
    )
    .unwrap();
    assert!(got.holds(&picture));
    assert!(
        got.sheet()
            .contains(&format!(r#"<legacyDrawing r:id="rId3"/>{header}"#))
    );
    let frames = got.part("/xl/drawings/vmlDrawing2.vml");
    assert!(frames.contains("_x0000_s1025"));
}

/// The VML part of a sheet that had `held`, once given `count` notes.
fn frames_after(held: &str, count: u32) -> String {
    let notes = (1..=count).map(|row| note(&format!("B{row}"), "a", ""));
    let bytes = both(&comments("", ""), &vml(held));
    noted(bytes, notes.collect()).unwrap().part(FRAMES_PART)
}

#[test]
fn the_groups_of_the_numbers_are_named_in_the_first_idmap() {
    let map = |data: &str| format!(r#"<o:idmap v:ext="edit"{data}/>"#);
    let last = r#"<v:shape id="_x0000_s2047"/>"#;
    for (data, held, count, expected) in [
        (r#" data="1""#, last, 1, r#" data="1,2""#),
        (r#" data="1""#, "", 1_023, r#" data="1""#),
        (r#" data="1""#, "", 1_024, r#" data="1,2""#),
        (r#" data="1, 2""#, last, 1, r#" data="1, 2""#),
        (r#" data="3""#, "", 1, r#" data="3,1""#),
        ("", "", 1, r#" data="1""#),
    ] {
        // A second one is left as it is.
        let second = map(r#" data="9""#);
        let held = |data: &str| format!("{}{second}{held}", map(data));
        let got = frames_after(&held(data), count);
        let start = vml(&held(expected)).replace("</xml>", "");
        assert!(got.starts_with(&start), "{data} {count}: {got:.400}");
    }
    // None is added to a part that has none.
    assert!(!frames_after("", 1).contains("idmap"));
}

#[test]
fn a_part_is_refused_when_no_numbers_are_left() {
    let most = u32::MAX - 65_536;
    let with = |id: &str| vml(&format!("<v:shape {id}/>"));
    let bytes = |id: &str| both(&comments("", ""), &with(id));
    let got = noted(
        bytes(&format!(r#"id="_x0000_s{most}""#)),
        vec![note("B2", "a", "")],
    );
    let got = got.unwrap().part(FRAMES_PART);
    assert!(got.contains(&b2(most + 1)), "{got}");
    for id in [
        format!(r#"id="_x0000_s{}""#, most + 1),
        format!(r#"id="a" o:spid="_x0000_s{}""#, most + 1),
        r#"id="_x0000_s4294967296""#.to_owned(),
    ] {
        assert_eq!(unsupported(bytes(&id)), FRAMES_PART, "{id}");
    }
}

#[test]
fn a_sheet_whose_relationships_do_not_say_which_parts_is_refused() {
    let texts = comments("", "");
    let frames = vml("");
    let given = (Some(texts.as_str()), Some(frames.as_str()));
    let (one, two) = (
        rel("rId2", "comments", "../comments1.xml"),
        rel("rId1", "vmlDrawing", "../drawings/vmlDrawing1.vml"),
    );
    let twice = format!("{one}{two}{}", rel("rId3", "comments", "../comments1.xml"));
    assert_eq!(unsupported(book(LEGACY, &twice, given)), RELS);
    let outside = format!(
        r#"{two}<Relationship Id="rId2" Type="{R}/comments" Target="https://example.com/" TargetMode="External"/>"#
    );
    assert_eq!(unsupported(book(LEGACY, &outside, (None, given.1))), RELS);
    for legacy in [
        r#"<legacyDrawing r:id="rId9"/>"#.to_owned(),
        r#"<legacyDrawing r:id="rId2"/>"#.to_owned(),
        "<legacyDrawing/>".to_owned(),
        LEGACY.repeat(2),
    ] {
        assert_eq!(unsupported(book(&legacy, &rels(), given)), RELS, "{legacy}");
    }
    let wrapped = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{LEGACY}</mc:Choice></mc:AlternateContent>"#
    );
    assert_eq!(unsupported(book(&wrapped, &rels(), given)), SHEET);
}

#[test]
fn a_part_that_another_sheet_has_too_is_refused() {
    let sheet = format!(r#"<worksheet xmlns="{NS}" xmlns:r="{R}">{LEGACY}</worksheet>"#);
    let wrap = |rels: &str| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
        )
    };
    let (texts, frames) = (comments("", ""), vml(""));
    for (kind, target, name) in [
        ("comments", "../comments1.xml", TEXTS_PART),
        ("vmlDrawing", "../drawings/vmlDrawing1.vml", FRAMES_PART),
    ] {
        let (first, second) = (wrap(&rels()), wrap(&rel("rId1", kind, target)));
        let parts = [
            (&RELS[1..], "", first.as_str()),
            ("xl/worksheets/_rels/sheet2.xml.rels", "", second.as_str()),
            (&TEXTS_PART[1..], COMMENTS, texts.as_str()),
            (&FRAMES_PART[1..], DRAWING, frames.as_str()),
        ];
        assert_eq!(unsupported(zip(&[&sheet, &sheet], &parts)), name);
    }
}

#[test]
fn a_part_that_is_not_read_as_the_one_it_is_meant_to_be_is_refused() {
    let list = "<commentList/>";
    let root = |body: &str| format!(r#"<comments xmlns="{NS}" {MC}>{body}</comments>"#);
    let wrap = |held: &str| {
        format!("<mc:AlternateContent><mc:Choice>{held}</mc:Choice></mc:AlternateContent>")
    };
    for texts in [
        root(list),
        root("<authors/>"),
        root(&format!("{list}<authors/>")),
        root(&format!("<authors/><authors/>{list}")),
        root(&format!("<authors/>{list}{list}")),
        root(&format!("<authors/>{list}").repeat(3)),
        root(&format!("{}{list}", wrap("<authors/>"))),
        root(&format!("<authors/>{list}{}", wrap(list))),
        root(&format!("<authors>{}</authors>{list}", wrap("<author/>"))),
        root(&format!(
            "<authors/><commentList>{}</commentList>",
            wrap("<comment/>")
        )),
        comments("", "").replace("comments", "sst"),
        comments("", "").replace(NS, "urn:x"),
        comments("", "<comment>"),
    ] {
        assert_eq!(unsupported(both(&texts, &vml(""))), TEXTS_PART, "{texts}");
    }
    // A line break in the caption of a form control is not well formed in the VML
    // that Excel writes.
    let caption = vml("<v:textbox><div>a<br>b</div></v:textbox>");
    for frames in [caption.as_str(), "<html/>", ""] {
        let bytes = both(&comments("", ""), frames);
        assert_eq!(unsupported(bytes), FRAMES_PART, "{frames}");
    }
}

#[test]
fn a_sheet_that_is_not_in_the_package_has_no_notes_to_read() {
    let edit = super::open(&super::sheet("<sheetData/>"));
    let error = edit.notes(&mut package(zip(&[], &[]))).unwrap_err();
    let NotesError::Write(WriteError::PartMissing { name }) = error else {
        panic!("{error}");
    };
    assert_eq!(name, SHEET);
}
