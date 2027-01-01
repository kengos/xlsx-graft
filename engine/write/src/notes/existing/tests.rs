//! What is read of the two parts: the cells with a note, whose note is the text
//! of a comment with replies, and the numbers of the shapes.

use super::{Comments, Drawing, comments, drawing};
use crate::scanned::PartReader;
use std::io::BufRead;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::{XmlLimits, XmlStreamReader};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// What `scan` makes of `text`.
fn read<T>(text: &str, scan: impl FnOnce(&mut PartReader<'_>) -> T) -> T {
    let mut bytes = text.as_bytes();
    let bytes: &mut dyn BufRead = &mut bytes;
    scan(&mut XmlStreamReader::new(bytes, &XmlLimits::default()))
}

fn texts(authors: &str, list: &str) -> Comments {
    let text = format!(
        r#"<comments xmlns="{NS}"><authors>{authors}</authors><commentList>{list}</commentList><extLst><author/><comment ref="Z9"/></extLst></comments>"#
    );
    read(&text, comments).unwrap().unwrap()
}

fn cells(cells: &[&str]) -> Vec<CellRef> {
    let cells = cells.iter();
    cells.map(|cell| CellRef::parse(cell).unwrap()).collect()
}

#[test]
fn the_cells_with_a_note_are_those_whose_ref_is_one_cell() {
    let list = r#"<comment ref="B2" authorId="0"/><comment ref=" A1 "><text/></comment><comment ref="C3:C3" authorId="x"/><comment ref="A1:B2"/><comment ref="A0"/><comment/><comments ref="D4"/><comment xmlns="urn:x" ref="D5"/>"#;
    let held = texts("<author>a</author><author/><x/>", list);
    assert!(held.noted.into_iter().eq(cells(&["A1", "B2", "C3"])));
    assert!(held.threaded.is_empty());
    assert_eq!(held.authors, 2);
}

#[test]
fn a_comment_by_an_author_that_starts_with_tc_has_replies() {
    for (author, is_thread) in [
        ("<author>tc={0-1}</author>", true),
        ("<author>tc=</author>", true),
        ("<author><!--c-->t<![CDATA[c]]>&#61;x</author>", true),
        ("<author>_x0074__x0063__x003D_{</author>", true),
        ("<author> tc=</author>", false),
        ("<author>tc</author>", false),
        ("<author>Tc=</author>", false),
        ("<author/>", false),
        ("<author xmlns='urn:x'>tc=</author><author/>", false),
    ] {
        let list = r#"<comment ref="A1" authorId="1"/><comment ref="B1" authorId="0"/><comment ref="C1" authorId="2"/>"#;
        let held = texts(&format!("<author>a</author>{author}"), list);
        let expected = if is_thread {
            cells(&["A1"])
        } else {
            Vec::new()
        };
        assert!(held.threaded.into_iter().eq(expected), "{author}");
    }
}

fn frames(body: &str) -> Option<Drawing> {
    let text = format!(
        r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">{body}</xml>"#
    );
    read(&text, drawing).unwrap()
}

#[test]
fn the_base_is_the_greatest_number_of_a_shape() {
    for (body, base) in [
        ("", 1024),
        (r#"<v:shape id="_x0000_s1"/>"#, 1024),
        (
            r#"<v:shape id="_x0000_s2000"/><v:shape id="_x0000_s1999"/>"#,
            2000,
        ),
        (
            r#"<v:group><x o:spid="_x0000_s2000" id="a"/></v:group>"#,
            2000,
        ),
        // None of them is the number of a shape.
        (
            r#"<v:shape id="_x0000_s2000a"/><v:shape id="_x0000_s"/>"#,
            1024,
        ),
        (
            r#"<v:shape id="_x0000_s+2000"/><v:shape id="_x0000_t2000"/>"#,
            1024,
        ),
        (
            r#"<v:shape spid="_x0000_s2000" v:spid="_x0000_s2000"/>"#,
            1024,
        ),
    ] {
        let found = frames(body).unwrap();
        assert_eq!((found.base, found.has_type), (base, false), "{body}");
    }
}

#[test]
fn the_shape_type_of_a_note_is_known_by_its_id() {
    for (body, has_type) in [
        (r#"<v:shapetype id="_x0000_t202"/>"#, true),
        (r#"<v:shapetype id="_x0000_t201"/>"#, false),
        (r#"<v:shapetype o:spid="_x0000_t202"/>"#, false),
        (r#"<shapetype id="_x0000_t202"/>"#, false),
        (r#"<v:shape id="_x0000_t202"/>"#, false),
    ] {
        assert_eq!(frames(body).unwrap().has_type, has_type, "{body}");
    }
}
