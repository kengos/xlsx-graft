//! The workbook the tests of the `note` op open, and the parts the op writes.

use super::auto_filter::{MAIN, R};
use super::hyperlink_book::{HEAD, book_with};
use crate::support::{rel_of, rels};

const COMMENTS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";
const DRAWING: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";

/// The parts of the notes of the sheet `Data`.
pub(super) const TEXTS: &str = "xl/comments1.xml";
pub(super) const FRAMES: &str = "xl/drawings/vmlDrawing1.vml";

/// What the sheet `Data` has after its rows when it names [`FRAMES`].
pub(super) const LEGACY: &str = r#"<legacyDrawing r:id="rId1"/>"#;

/// A relationship to the part `target` of frames or of notes.
pub(super) fn frames_rel(id: &str, target: &str) -> String {
    rel_of(id, &format!("{R}/vmlDrawing"), target)
}

pub(super) fn texts_rel(id: &str, target: &str) -> String {
    rel_of(id, &format!("{R}/comments"), target)
}

/// The relationships to [`FRAMES`] and [`TEXTS`].
pub(super) fn both_rels() -> String {
    frames_rel("rId1", "../drawings/vmlDrawing1.vml") + &texts_rel("rId2", "../comments1.xml")
}

/// The workbook of `hyperlink_book` with `after` after the rows of the sheet
/// `Data`, the relationships `related`, the parts [`TEXTS`] and [`FRAMES`] given,
/// and the parts `more`.
pub(super) fn noted(
    (after, related): (&str, &str),
    (texts, frames): (Option<&str>, Option<&str>),
    more: &[(&str, &str, &str)],
) -> Vec<u8> {
    let mut parts = Vec::new();
    parts.extend(texts.map(|text| (TEXTS, COMMENTS, text)));
    parts.extend(frames.map(|text| (FRAMES, DRAWING, text)));
    parts.extend(more);
    let data = format!("{HEAD}{after}</worksheet>");
    book_with(&data, &rels(related), &parts)
}

/// A workbook whose sheet `Data` has both parts.
pub(super) fn both(texts: &str, frames: &str) -> Vec<u8> {
    noted((LEGACY, &both_rels()), (Some(texts), Some(frames)), &[])
}

/// The `note` op of the sheet `sheet` on `at`, with the JSON `rest`.
pub(super) fn note_on(sheet: &str, at: &str, rest: &str) -> String {
    format!(r#"{{"op":"note","sheet":"{sheet}","at":"{at}",{rest}}}"#)
}

/// The `note` op of the sheet `Data` on `at`.
pub(super) fn note(at: &str, text: &str, author: &str) -> String {
    note_on(
        "Data",
        at,
        &format!(r#""text":"{text}","author":"{author}""#),
    )
}

/// A `comments` of `authors` and `list`.
pub(super) fn comments(authors: &str, list: &str) -> String {
    format!(
        r#"<comments xmlns="{MAIN}"><authors>{authors}</authors><commentList>{list}</commentList></comments>"#
    )
}

/// The `comments` part the engine makes.
pub(super) fn new_comments(authors: &str, list: &str) -> String {
    let declaration = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    declaration.to_owned() + &comments(authors, list)
}

/// The `comment` of `cell` by the author `author`.
pub(super) fn comment(cell: &str, author: u32, text: &str) -> String {
    format!(
        r#"<comment ref="{cell}" authorId="{author}"><text><t xml:space="preserve">{text}</t></text></comment>"#
    )
}

/// The `xml` of frames that holds `body`.
pub(super) fn vml(body: &str) -> String {
    format!(
        r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel">{body}</xml>"#
    )
}

/// The `o:shapelayout` that names the groups `data`.
pub(super) fn map(data: &str) -> String {
    format!(r#"<o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="{data}"/></o:shapelayout>"#)
}

/// The type of the frames.
pub(super) const TYPE: &str = r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#;

/// The frame numbered `number` at `anchor`, of the cell in the row and the column
/// given, counted from 0.
pub(super) fn frame(number: u32, anchor: &str, (row, column): (u32, u32)) -> String {
    format!(
        r##"<v:shape id="_x0000_s{number}" type="#_x0000_t202" style="position:absolute;visibility:hidden" fillcolor="#ffffe1" o:insetmode="auto"><v:fill color2="#ffffe1"/><v:shadow on="t" color="black" obscured="t"/><v:path o:connecttype="none"/><v:textbox style="mso-direction-alt:auto"><div style="text-align:left"></div></v:textbox><x:ClientData ObjectType="Note"><x:MoveWithCells/><x:SizeWithCells/><x:Anchor>{anchor}</x:Anchor><x:AutoFill>False</x:AutoFill><x:Row>{row}</x:Row><x:Column>{column}</x:Column></x:ClientData></v:shape>"##
    )
}

/// The frame of `B2` over columns of 64 pixels.
pub(super) fn b2(number: u32) -> String {
    frame(number, "2, 15, 0, 10, 4, 15, 4, 4", (1, 1))
}
