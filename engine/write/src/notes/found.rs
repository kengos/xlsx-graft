//! [`found`]: which parts hold the notes of a sheet, by its relationships, and
//! [`SheetNotes`], what they hold.

use super::NotesError;
use super::existing::{Comments, Drawing, comments, drawing};
use crate::scanned::{PartReader, scanned};
use crate::structure::RELATIONSHIPS;
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::{Package, Part, PartName, Relationship, RelationshipSource, Target};
use xlsx_graft_xml::{XmlLimits, XmlStreamError};

/// The end of the type of the relationship to the part of the texts.
pub(super) const COMMENTS_TYPE: &str = "/comments";
/// The end of the type of the relationship to a VML part.
pub(super) const DRAWING_TYPE: &str = "/vmlDrawing";

/// The notes a sheet of the workbook has; none for a sheet that was added.
#[derive(Debug, Default)]
pub struct SheetNotes {
    /// The part of the texts, and what it holds.
    pub(super) comments: Option<(PartName, Comments)>,
    /// The part of the frames, which may hold form controls alone.
    pub(super) drawing: Option<(PartName, Drawing)>,
}

impl SheetNotes {
    /// What the parts `found` of `package` hold.
    ///
    /// # Errors
    ///
    /// [`NotesError::Unsupported`] with the part that is not what it is meant to
    /// be, and [`NotesError::Write`] when reading the package fails.
    pub(crate) fn read<R: Read + Seek>(
        package: &mut Package<R>,
        found: Found,
        limits: &XmlLimits,
    ) -> Result<Self, NotesError> {
        Ok(Self {
            comments: part(package, found.comments, limits, comments)?,
            drawing: part(package, found.drawing, limits, drawing)?,
        })
    }

    /// Whether `cell` has a comment with replies. Excel keeps its text as a note
    /// too, whose author starts with `tc=`; a note put in its place would hide
    /// the replies.
    #[must_use]
    pub fn is_threaded(&self, cell: CellRef) -> bool {
        let comments = self.comments.as_ref();
        comments.is_some_and(|(_, comments)| comments.threaded.contains(&cell))
    }
}

/// The parts of the notes of a sheet, by their index among those of the package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Found {
    /// The part of the texts.
    pub(crate) comments: Option<usize>,
    /// The part of the frames.
    pub(crate) drawing: Option<usize>,
}

/// The name of the part `index` of `package`, when there is one, and what `scan`
/// makes of it.
fn part<R: Read + Seek, T>(
    package: &mut Package<R>,
    index: Option<usize>,
    limits: &XmlLimits,
    scan: fn(&mut PartReader<'_>) -> Result<Option<T>, XmlStreamError>,
) -> Result<Option<(PartName, T)>, NotesError> {
    let name = index.and_then(|index| Some((index, package.parts().get(index)?.name().clone())));
    let Some((index, name)) = name else {
        return Ok(None);
    };
    match scanned(package, index, limits, scan)? {
        Some(held) => Ok(Some((name, held))),
        None => Err(NotesError::Unsupported { part: name }),
    }
}

/// Whether `relationship` is of a type that ends with `end`.
fn is_of(relationship: &Relationship, end: &str) -> bool {
    let start = relationship.rel_type().strip_suffix(end);
    start.is_some_and(|start| RELATIONSHIPS.contains(&start))
}

/// The part that `relationship`, one of the sheet `sheet` of `parts`, targets,
/// when nothing but the sheet targets it.
fn own(parts: &[Part], sheet: usize, relationship: &Relationship) -> Result<usize, PartName> {
    let part = match relationship.target() {
        Target::Internal(index) => parts.get(*index).map(|part| (*index, part)),
        Target::External(_) => None,
    };
    let source = RelationshipSource::Part(sheet);
    match part {
        Some((index, part)) if part.incoming().iter().all(|from| from.source == source) => {
            Ok(index)
        }
        Some((_, part)) => Err(part.name().clone()),
        None => Err(relationships_of(parts, sheet)),
    }
}

/// The name of the Relationships part of the part `sheet` of `parts`.
fn relationships_of(parts: &[Part], sheet: usize) -> PartName {
    let part = parts
        .get(sheet)
        .map(|part| part.name().relationships_part());
    part.unwrap_or_else(PartName::package_relationships)
}

/// The parts of the notes of the sheet `sheet` of `parts`. `drawing` is what its
/// `legacyDrawing` names, when it has one: the number of a relationship of the
/// sheet, or nothing.
///
/// # Errors
///
/// The part that says that a note cannot be added: the Relationships part of the
/// sheet when it has more than one relationship to a part of texts, when that
/// one is to what is outside the package, or when the `legacyDrawing` names no
/// VML part; one of the two parts when something else than the sheet targets it.
pub(crate) fn found(
    parts: &[Part],
    sheet: usize,
    drawing: Option<Option<usize>>,
) -> Result<Found, PartName> {
    let relationships = parts.get(sheet).map_or(&[][..], Part::relationships);
    let unclear = || relationships_of(parts, sheet);
    let mut texts = relationships
        .iter()
        .filter(|held| is_of(held, COMMENTS_TYPE));
    let comments = texts.next().map(|held| own(parts, sheet, held));
    if texts.next().is_some() {
        return Err(unclear());
    }
    let named = drawing.map(|number| {
        let held = number.and_then(|number| relationships.get(number));
        let held = held.filter(|held| is_of(held, DRAWING_TYPE));
        own(parts, sheet, held.ok_or_else(unclear)?)
    });
    Ok(Found {
        comments: comments.transpose()?,
        drawing: named.transpose()?,
    })
}
