//! [`NoteParts`]: the two parts of the notes of each sheet, changed or added.

use super::comments::{CommentsRewriter, Texts};
use super::existing::{Drawing, FIRST_BASE};
use super::found::{COMMENTS_TYPE, DRAWING_TYPE, SheetNotes};
use super::vml::{DrawingRewriter, Shapes};
use super::{Note, anchor::Frames};
use crate::edit::Added;
use crate::sheet::ColumnSpans;
use crate::structure::{RELATIONSHIPS, free_part, media};
use crate::{Link, LinkSource, PackageEdit, PartWriter, WriteError, WriteLimits};
use std::collections::BTreeSet;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;

/// The media type of the part of the texts.
const COMMENTS_MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";
/// The media type of a VML part.
const DRAWING_MEDIA: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";

/// A series of parts of one kind.
#[derive(Debug)]
struct Series {
    /// The name of a part before its number, and its extension.
    stem: String,
    extension: &'static str,
    /// The number to look for a free name from.
    next: usize,
    /// The media type of the parts.
    media: &'static str,
    /// The end of the type of the relationship to one.
    rel_type: &'static str,
}

/// Gives sheets their notes in a [`PackageEdit`] of the package a
/// [`StructureEdit`](crate::structure::StructureEdit) was opened from:
/// [`StructureEdit::note_parts`](crate::structure::StructureEdit::note_parts)
/// makes one, before the edit is applied.
///
/// The parts added are `comments<N>.xml` and `drawings/vmlDrawing<N>.vml` in the
/// folder of the workbook part, each `N` the least number that no part of the
/// opened workbook and no part added before has (the name of a part that the edit
/// removes stays taken).
#[derive(Debug)]
pub struct NoteParts {
    /// The keys of the names that a part may not take.
    taken: BTreeSet<String>,
    comments: Series,
    drawings: Series,
    limits: WriteLimits,
}

impl Series {
    /// The parts whose names start with `stem`.
    fn new(
        stem: String,
        extension: &'static str,
        media: &'static str,
        rel_type: &'static str,
    ) -> Self {
        Self {
            stem,
            extension,
            next: 1,
            media,
            rel_type,
        }
    }

    /// Adds the next part of the series to `edit`, written by `writer`, with a
    /// relationship from `sheet`, whose `Id` it returns.
    fn add<R: Read + Seek>(
        &mut self,
        taken: &mut BTreeSet<String>,
        edit: &mut PackageEdit<'_, R>,
        sheet: &PartName,
        writer: Box<dyn PartWriter>,
    ) -> Result<String, WriteError> {
        let (name, number) = free_part((&self.stem, self.extension), self.next, taken)?;
        self.next = number.saturating_add(1);
        let link = Link {
            source: LinkSource::Part(sheet.clone()),
            rel_type: format!("{}{}", RELATIONSHIPS[0], self.rel_type),
        };
        let part = Added {
            name,
            content_type: media(self.media)?,
            writer,
        };
        edit.add_linked(part, link)
    }
}

impl NoteParts {
    /// For a workbook whose workbook part is in `folder`, with the names `taken`,
    /// whose parts are read under `limits`.
    pub(crate) fn new(folder: &str, taken: BTreeSet<String>, limits: WriteLimits) -> Self {
        let comments = format!("{folder}/comments");
        let drawings = format!("{folder}/drawings/vmlDrawing");
        Self {
            taken,
            comments: Series::new(comments, "xml", COMMENTS_MEDIA, COMMENTS_TYPE),
            drawings: Series::new(drawings, "vml", DRAWING_MEDIA, DRAWING_TYPE),
            limits,
        }
    }

    /// Gives the worksheet `sheet` (a part of the package, or one an earlier call
    /// of `edit` added) the notes `notes`, in the order their authors are
    /// written; of two notes of one cell, the later. `had` is what the sheet
    /// has, and `columns` how wide its columns are.
    ///
    /// A note on a cell that has one takes the place of its text and its author,
    /// and the frame of the cell is left as it is. Another note gets a hidden
    /// frame, in the part of the frames the sheet has or in a new one: then the
    /// `Id` of the relationship to it is returned, which the worksheet names in
    /// its `legacyDrawing`.
    ///
    /// # Errors
    ///
    /// The error of [`PackageEdit::add`] and of [`PackageEdit::replace`].
    pub fn add<R: Read + Seek>(
        &mut self,
        edit: &mut PackageEdit<'_, R>,
        sheet: &PartName,
        had: SheetNotes,
        notes: Vec<Note>,
        columns: &ColumnSpans,
    ) -> Result<Option<String>, WriteError> {
        if notes.is_empty() {
            return Ok(None);
        }
        let texts = Texts::new(notes);
        let noted = had.comments.as_ref().map(|(_, held)| &held.noted);
        let is_new = |cell: &_| noted.is_none_or(|noted| !noted.contains(cell));
        let cells: Vec<_> = texts.cells().filter(is_new).collect();
        let limits = self.limits.xml;
        match had.comments {
            Some((part, held)) => {
                let rewriter = CommentsRewriter::new(texts, held, limits);
                edit.replace(&part, Box::new(rewriter))?;
            }
            None => {
                (self.comments).add(&mut self.taken, edit, sheet, Box::new(texts))?;
            }
        }
        if cells.is_empty() {
            return Ok(None);
        }
        let none = Drawing {
            base: FIRST_BASE,
            has_type: false,
        };
        let shapes = |held| Shapes {
            cells,
            frames: Frames::new(columns),
            held,
        };
        match had.drawing {
            Some((part, held)) => {
                let rewriter = DrawingRewriter::new(shapes(held), limits);
                edit.replace(&part, Box::new(rewriter))?;
                Ok(None)
            }
            None => {
                let writer = Box::new(shapes(none));
                let id = (self.drawings).add(&mut self.taken, edit, sheet, writer)?;
                Ok(Some(id))
            }
        }
    }
}
