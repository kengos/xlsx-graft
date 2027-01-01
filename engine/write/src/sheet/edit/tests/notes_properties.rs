//! A property of `notes` and `NoteParts` on parts of any shape: `authors`,
//! `commentList` and `legacyDrawing` left out, repeated, out of order or wrapped
//! in `mc:AlternateContent`, a root with a prefix, an attribute twice, an
//! `authorId` of no author, a `ref` that is no cell, an `r:id` that names nothing
//! or another part, numbers of shapes that are none, and XML that is cut.
//! Nothing panics, and the two parts have what they had byte for byte, but for
//! the notes replaced and those added, or the sheet takes no note.

use super::notes::{FRAMES_PART, LEGACY, O, RELS, TEXTS_PART, V, X, book, both, note, noted, rels};
use super::wrapped::MC;
use super::{NS, SHEET, part};
use crate::notes::NotesError;
use crate::sheet::SheetEdit;
use crate::{PackageEdit, WriteLimits};
use proptest::prelude::*;
use xlsx_graft_diagnostics::Diagnostics;

/// What a `commentList` holds; `{p}` is the prefix of the root.
const NOTES: &[&str] = &[
    r#"<{p}comment ref="A1" authorId="0"><{p}text><{p}t>x</{p}t></{p}text></{p}comment>"#,
    r#"<{p}comment ref="A1" authorId="99"/>"#,
    r#"<{p}comment authorId="0" ref='B2' shapeId="0"></{p}comment>"#,
    r#"<{p}comment ref="C3" authorId="1"/>"#,
    r#"<{p}comment ref="A0" authorId="x"/>"#,
    r#"<{p}comment ref="A1:C3" authorId="1"/>"#,
    r#"<{p}comment ref="" ref="A1"/>"#,
    "<{p}comment/>",
    r#"<q:comment xmlns:q="urn:q" ref="A1"/>"#,
    "<!--c-->",
    "\n",
];

/// What an `authors` holds.
const AUTHORS: &[&str] = &[
    "<{p}author>Kim</{p}author>",
    "<{p}author/>",
    "<{p}author>tc={1}</{p}author>",
    "<q:author xmlns:q='urn:q'>Lee</q:author>",
    "<!--a-->",
];

/// A child of a `comments`.
#[derive(Debug, Clone)]
enum Child {
    Authors(Vec<&'static str>),
    List(Vec<&'static str>),
    /// One of them in a wrapper, or with one in it.
    Wrapped(String),
    Other,
}

fn element(name: &str, held: &str) -> String {
    format!("<{{p}}{name}>{held}</{{p}}{name}>")
}

fn wrapped(held: &str) -> String {
    format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x">{held}</mc:Choice></mc:AlternateContent>"#
    )
}

const OTHER: &str = "<{p}extLst><{p}comment ref=\"A1\"/></{p}extLst>";

impl Child {
    /// The child, once the notes of `A1` are replaced and the others added when
    /// `new` gives what is written.
    fn text(&self, new: Option<(&str, &str)>) -> String {
        match (self, new) {
            (Self::Authors(held), None) => element("authors", &held.concat()),
            (Self::Authors(held), Some((author, _))) => {
                element("authors", &(held.concat() + author))
            }
            (Self::List(held), None) => element("commentList", &held.concat()),
            (Self::List(held), Some((_, note))) => {
                let on_a1 = |text: &str| text.starts_with("<{p}comment ref=\"A1\" ");
                let mut note = Some(note);
                let mut list = String::new();
                for held in held {
                    if on_a1(held) {
                        list += note.take().unwrap_or_default();
                    } else {
                        list += held;
                    }
                }
                element("commentList", &(list + note.unwrap_or_default()))
            }
            (Self::Wrapped(text), _) => text.clone(),
            (Self::Other, _) => OTHER.to_owned(),
        }
    }
}

fn some(of: &'static [&'static str]) -> impl Strategy<Value = Vec<&'static str>> {
    proptest::collection::vec(proptest::sample::select(of), 0..=4)
}

/// The children of a `comments`, most often an `authors` and a `commentList`.
fn children() -> impl Strategy<Value = Vec<Child>> {
    let authors = || some(AUTHORS).prop_map(Child::Authors);
    let list = || some(NOTES).prop_map(Child::List);
    let any = prop_oneof![
        2 => authors(),
        2 => list(),
        1 => some(AUTHORS).prop_map(|held| Child::Wrapped(wrapped(&element("authors", &held.concat())))),
        1 => some(NOTES).prop_map(|held| Child::Wrapped(element("commentList", &wrapped(&held.concat())))),
        1 => Just(Child::Other),
    ];
    prop_oneof![
        3 => (authors(), list()).prop_map(|(authors, list)| vec![authors, Child::Other, list]),
        1 => proptest::collection::vec(any, 0..4),
    ]
}

/// The `comments` of `body`, whose elements have a prefix when `prefixed`.
fn texts(body: &str, prefixed: bool) -> String {
    let (p, xmlns) = if prefixed { ("x:", ":x") } else { ("", "") };
    format!(r#"<{{p}}comments xmlns{xmlns}="{NS}">{body}</{{p}}comments>"#).replace("{p}", p)
}

/// What a VML part holds, none of which a note changes.
const SHAPES: &[&str] = &[
    r#"<v:shape id="_x0000_s1025"><x:ClientData ObjectType="Note"/></v:shape>"#,
    r#"<v:shape id="a" o:spid="_x0000_s3000"/>"#,
    r#"<v:shape id="_x0000_s99999999999"/>"#,
    r#"<v:shape id="_x0000_s" id="_x0000_s5"/>"#,
    r#"<v:shapetype id="_x0000_t202"/>"#,
    r#"<o:shapelayout v:ext="edit"><o:regrouptable/></o:shapelayout>"#,
    "<!--s-->",
    "text",
];

/// A share (of 1,000) of a text to cut it at, most often all of it.
fn share() -> impl Strategy<Value = usize> {
    prop_oneof![9 => Just(1_000_usize), 1 => 0..1_000_usize]
}

/// Why the part of the texts of `children`, when `cut` or whole, takes no note.
fn texts_fault(children: &[Child], cut: bool) -> Option<&'static str> {
    let held: String = children.iter().map(|child| child.text(None)).collect();
    let kinds: Vec<bool> = (children.iter())
        .filter_map(|child| match child {
            Child::Authors(_) => Some(true),
            Child::List(_) => Some(false),
            Child::Wrapped(_) | Child::Other => None,
        })
        .collect();
    let faults = [
        (cut, "cut"),
        (held.contains(r#"ref="" ref="#), "an attribute twice"),
        (held.contains("AlternateContent"), "wrapped"),
        (
            kinds != [true, false],
            "not one authors, then one commentList",
        ),
    ];
    faults.into_iter().find_map(|(is, why)| is.then_some(why))
}

/// Why the part of the frames that holds `shapes`, when `cut` or whole, takes no
/// note.
fn frames_fault(shapes: &[&str], cut: bool) -> Option<&'static str> {
    let held = shapes.concat();
    let faults = [
        (cut, "cut"),
        (held.contains("_x0000_s99999999999"), "a number too large"),
        (held.contains(r#"id="_x0000_s" id="#), "an attribute twice"),
    ];
    faults.into_iter().find_map(|(is, why)| is.then_some(why))
}

fn cut(text: &str, share: usize) -> String {
    text[..text.len() * share / 1_000].to_owned()
}

proptest! {
    #[test]
    fn parts_of_any_shape_are_written_with_the_notes_alone_changed_or_refused(
        children in children(),
        prefixed in any::<bool>(),
        shapes in some(SHAPES),
        (texts_share, frames_share) in (share(), share()),
    ) {
        let concat = |new| children.iter().map(|child| child.text(new)).collect::<String>();
        let before = texts(&concat(None), prefixed);
        let start = format!(
            r#"<xml xmlns:v="{V}" xmlns:o="{O}" xmlns:x="{X}">{}"#,
            shapes.concat()
        );
        let frames = format!("{start}</xml>");
        let (given, drawn) = (cut(&before, texts_share), cut(&frames, frames_share));
        let texts_fault = texts_fault(&children, given != before);
        let frames_fault = frames_fault(&shapes, drawn != frames);
        match noted(both(&given, &drawn), vec![note("A1", "new", "Lee")]) {
            Ok(got) => {
                prop_assert_eq!((texts_fault, frames_fault), (None, None));
                let held = concat(None);
                let authors = held.matches("<{p}author>").count() + held.matches("<{p}author/>").count();
                let note = format!(
                    r#"<{{p}}comment ref="A1" authorId="{authors}"><{{p}}text><{{p}}t xml:space="preserve">new</{{p}}t></{{p}}text></{{p}}comment>"#
                );
                let new = concat(Some(("<{p}author>Lee</{p}author>", &note)));
                prop_assert_eq!(got.part(TEXTS_PART), texts(&new, prefixed));
                // What names the two parts stays as it was.
                let input = super::package(both(&before, &frames));
                let unedited = super::finish(PackageEdit::new(input));
                for name in [SHEET, RELS] {
                    prop_assert_eq!(got.part(name), unedited.part(name));
                }
                let after = got.part(FRAMES_PART);
                let added = after.strip_prefix(&start).and_then(|rest| rest.strip_suffix("</xml>"));
                let replaced = held.contains("<{p}comment ref=\"A1\" ");
                prop_assert_eq!(added.map(|added| added.matches("<v:shape ").count()), Some(usize::from(!replaced)));
            }
            Err(NotesError::Unsupported { part }) => {
                // The texts are read first.
                let fault = match (texts_fault, frames_fault) {
                    (Some(_), _) => Some(TEXTS_PART),
                    (None, Some(_)) => Some(FRAMES_PART),
                    (None, None) => None,
                };
                prop_assert_eq!(Some(part.as_str()), fault);
            }
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        }
    }

    #[test]
    fn a_sheet_names_its_parts_or_is_refused(
        drawing in prop_oneof![
            Just(""),
            Just(LEGACY),
            Just(r#"<legacyDrawing r:id="rId2"/>"#),
            Just(r#"<legacyDrawing id="rId1"/>"#),
            Just(r#"<legacyDrawing r:id="rId1" r:id="rId2"/>"#),
            Just(r#"<legacyDrawing r:id="rId1"/><legacyDrawing r:id="rId1"/>"#),
            Just(r#"<legacyDrawingHF r:id="rId1"/>"#),
        ],
        twice in any::<bool>(),
    ) {
        let rels = if twice { rels().repeat(2) } else { rels() };
        let texts = format!(r#"<comments xmlns="{NS}"><authors/><commentList/></comments>"#);
        let bytes = book(drawing, &rels, (Some(&texts), Some("<xml/>")));
        let mut diagnostics = Diagnostics::new();
        let limits = xlsx_graft_package::Limits::default();
        let bytes = std::io::Cursor::new(bytes);
        let package = xlsx_graft_package::Package::open(bytes, &limits, &mut diagnostics);
        let mut package = package.unwrap().unwrap();
        let edit = SheetEdit::open(&mut package, &part(SHEET), &WriteLimits::default(), &mut diagnostics);
        if let Some(edit) = edit.unwrap() {
            let read = edit.notes(&mut package).map(drop);
            let unsupported = matches!(read, Err(NotesError::Unsupported { .. }));
            prop_assert!(read.is_ok() || unsupported);
            if [LEGACY, "", r#"<legacyDrawingHF r:id="rId1"/>"#].contains(&drawing) && !twice {
                prop_assert!(read.is_ok());
            }
        }
    }
}
