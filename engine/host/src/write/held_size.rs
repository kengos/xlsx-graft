//! What links and notes take of the bytes a session holds for its texts, counted
//! before anything is written. A Relationships part with a long prefix on its root, or with
//! comments, can take more.

use super::content_op::NoteOp;
use std::convert::Infallible;
use std::io::{Read, Seek};
use xlsx_graft_cell::{escape, xml_attribute, xml_text};
use xlsx_graft_package::{Package, Relationship, Target};

/// What a link takes besides its texts: its relationship takes no more.
const LINK: usize = 160;

/// What a note takes besides its texts. Its frame, which is the same for every
/// note but for a few numbers, is not counted.
const NOTE: usize = 160;

/// What the element of a relationship takes besides the values of its `Id`,
/// `Type` and `Target`, at most.
const RELATIONSHIP: usize = 64;

/// What a link takes whose URL is written in a relationship as `target`, and
/// whose element holds `texts`.
pub(in crate::write) fn of_link<'t>(
    target: &str,
    texts: impl Iterator<Item = &'t String>,
) -> usize {
    LINK + attribute(target) + texts.map(|text| xstring(text, attribute)).sum::<usize>()
}

/// What the note of `op` takes.
pub(in crate::write) fn of_note(op: &NoteOp) -> usize {
    NOTE + xstring(&op.text, element) + xstring(&op.author, element)
}

/// What the relationships of the part `index` of `package` take, counted as
/// those of links are.
pub(in crate::write) fn of_relationships<R: Read + Seek>(
    package: &Package<R>,
    index: usize,
) -> usize {
    let part = package.parts().get(index);
    let held = part.map_or(&[][..], |part| part.relationships());
    let size = |relationship: &Relationship| {
        let target = match relationship.target() {
            Target::External(target) => attribute(target),
            Target::Internal(part) => {
                (package.parts().get(*part)).map_or(0, |part| attribute(&part.name().to_string()))
            }
        };
        let named = attribute(relationship.id()) + attribute(relationship.rel_type());
        target + LINK.max(RELATIONSHIP + named)
    };
    held.iter().map(size).sum()
}

/// The bytes `text` takes in UTF-8 as the value of an XML attribute.
fn attribute(text: &str) -> usize {
    let mut bytes = 0;
    xml_attribute::<Infallible>(text, |piece| {
        bytes += piece.len();
        Ok(())
    })
    .unwrap_or_default();
    bytes
}

/// The bytes `text` takes in UTF-8 as the text of an XML element.
fn element(text: &str) -> usize {
    let mut bytes = 0;
    xml_text::<Infallible>(text, |piece| {
        bytes += piece.len();
        Ok(())
    })
    .unwrap_or_default();
    bytes
}

/// The bytes `text` takes as an `ST_Xstring` value that is written as `of`
/// counts.
fn xstring(text: &str, of: fn(&str) -> usize) -> usize {
    let mut bytes = 0;
    escape::<Infallible>(text, |piece| {
        bytes += of(piece);
        Ok(())
    })
    .unwrap_or_default();
    bytes
}
