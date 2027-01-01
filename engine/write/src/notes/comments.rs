//! The part of the texts (`comments`, ECMA-376-1:2016 §18.7.6): [`Texts`], the
//! notes as it writes them, is the writer of a new one, and [`CommentsRewriter`]
//! puts them in the one a sheet has.

use super::Note;
use super::existing::{Comments, cell_of};
use crate::sheet::{is_main, through};
use crate::structure::MAIN;
use crate::{PartRewriter, PartWriter, WriteError};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, BufRead, Write};
use xlsx_graft_cell::{CellRef, escape, xml_text};
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlRewriter};

type Rw<'a> = XmlRewriter<&'a mut dyn BufRead, &'a mut dyn Write>;

/// The start tag of an element, and whether it has an end tag.
type Opened = (BytesStart<'static>, bool);

/// The text of a note, and the position of its author among those added.
#[derive(Debug)]
struct Text {
    author: u32,
    text: String,
}

/// Notes, each author written once.
#[derive(Debug)]
pub(super) struct Texts {
    /// In the order of the first note of each.
    authors: Vec<String>,
    /// By their cells: from the top row of the sheet down and, in a row, from the
    /// left.
    notes: BTreeMap<CellRef, Text>,
}

/// Writes `text` as an `ST_Xstring` element content (ECMA-376-1:2016 §22.9.2.19).
fn write_text(out: &mut dyn Write, text: &str) -> io::Result<()> {
    escape(text, |piece| {
        xml_text(piece, |piece| out.write_all(piece.as_bytes()))
    })
}

impl Texts {
    /// Those of `notes`; of two notes of one cell, the later.
    pub(super) fn new(notes: Vec<Note>) -> Self {
        let mut numbers = HashMap::new();
        let mut given = BTreeMap::new();
        for Note { cell, text, author } in notes {
            let next = u32::try_from(numbers.len()).unwrap_or(u32::MAX);
            let author = *numbers.entry(author).or_insert(next);
            given.insert(cell, Text { author, text });
        }
        let mut authors: Vec<(String, u32)> = numbers.into_iter().collect();
        authors.sort_unstable_by_key(|(_, number)| *number);
        Self {
            authors: authors.into_iter().map(|(author, _)| author).collect(),
            notes: given,
        }
    }

    /// The cells of the notes, in the order the notes are written.
    pub(super) fn cells(&self) -> impl Iterator<Item = CellRef> {
        self.notes.keys().copied()
    }

    /// Writes an `author` for each author. `prefix` goes before each name.
    fn write_authors(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        self.authors.iter().try_for_each(|author| {
            write!(out, "<{prefix}author>")?;
            write_text(out, author)?;
            write!(out, "</{prefix}author>")
        })
    }
}

/// Writes the `comment` of `note` on `cell`, whose authors come after `authors`
/// others in the part.
fn write_note(
    out: &mut dyn Write,
    prefix: &str,
    (cell, note): (CellRef, &Text),
    authors: u32,
) -> io::Result<()> {
    let author = authors.saturating_add(note.author);
    write!(
        out,
        "<{prefix}comment ref=\"{cell}\" authorId=\"{author}\"><{prefix}text><{prefix}t xml:space=\"preserve\">"
    )?;
    write_text(out, &note.text)?;
    write!(out, "</{prefix}t></{prefix}text></{prefix}comment>")
}

impl PartWriter for Texts {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        write!(
            out,
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<comments xmlns=\"{}\"><authors>",
            MAIN[0]
        )?;
        self.write_authors(out, "")?;
        out.write_all(b"</authors><commentList>")?;
        for (cell, note) in &self.notes {
            write_note(out, "", (*cell, note), 0)?;
        }
        out.write_all(b"</commentList></comments>")?;
        Ok(())
    }
}

/// Writes the part of the texts a sheet has with notes added, and every byte it
/// does not change as it was.
pub(super) struct CommentsRewriter {
    texts: Texts,
    /// What the part holds.
    held: Comments,
    /// The cells with a note added of which a `comment` was met: one more for the
    /// same cell is left out.
    replaced: BTreeSet<CellRef>,
    limits: XmlLimits,
}

impl CommentsRewriter {
    /// The rewriter that gives the part that holds `held` the notes `texts`.
    pub(super) fn new(texts: Texts, held: Comments, limits: XmlLimits) -> Self {
        Self {
            texts,
            held,
            replaced: BTreeSet::new(),
            limits,
        }
    }

    /// Writes the child `child` of the root.
    fn child(&mut self, rw: &mut Rw<'_>, child: Opened) -> Result<(), WriteError> {
        let name = rw.resolve_element(child.0.name());
        let (authors, list) = (is_main(&name, "authors"), is_main(&name, "commentList"));
        if !(authors || list) {
            return copy(rw, child);
        }
        let (start, opened) = child;
        let name = start.name().as_ref().to_owned();
        let prefix = name.split_once(':').map(|(prefix, _)| format!("{prefix}:"));
        let prefix = prefix.unwrap_or_default();
        rw.write(Event::Start(start))?;
        let mut buf = Vec::new();
        while opened && let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(held) if list => {
                    self.comment(rw, &prefix, (held.into_owned(), true))?;
                }
                Event::Empty(held) if list => {
                    self.comment(rw, &prefix, (held.into_owned(), false))?;
                }
                Event::Start(held) => copy(rw, (held.into_owned(), true))?,
                Event::End(_) => break,
                other => rw.write(other)?,
            }
        }
        let out = rw.output_mut();
        if authors {
            self.texts.write_authors(out, &prefix)?;
        } else {
            let added = self.texts.notes.iter();
            for (cell, note) in added.filter(|(cell, _)| !self.held.noted.contains(cell)) {
                write_note(out, &prefix, (*cell, note), self.held.authors)?;
            }
        }
        write!(out, "</{name}>")?;
        Ok(())
    }

    /// Writes the child `child` of the `commentList`, or the note that takes its
    /// place.
    fn comment(&mut self, rw: &mut Rw<'_>, prefix: &str, child: Opened) -> Result<(), WriteError> {
        let is_note = is_main(&rw.resolve_element(child.0.name()), "comment");
        let cell = cell_of(&child.0).filter(|_| is_note);
        let Some((cell, note)) = cell.and_then(|cell| self.texts.notes.get_key_value(&cell)) else {
            return copy(rw, child);
        };
        through(rw, usize::from(child.1), false)?;
        if self.replaced.insert(*cell) {
            write_note(rw.output_mut(), prefix, (*cell, note), self.held.authors)?;
        }
        Ok(())
    }
}

/// Writes the element `start` and the rest of it as they are.
fn copy(rw: &mut Rw<'_>, (start, opened): Opened) -> Result<(), WriteError> {
    if !opened {
        return Ok(rw.write(Event::Empty(start))?);
    }
    rw.write(Event::Start(start))?;
    through(rw, 1, true)
}

impl PartRewriter for CommentsRewriter {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rw: Rw<'_> = XmlRewriter::new(original, out, &self.limits);
        let mut buf = Vec::new();
        let mut at_root = true;
        while let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(root) if at_root => {
                    at_root = false;
                    rw.write(Event::Start(root))?;
                }
                Event::Start(child) => self.child(&mut rw, (child.into_owned(), true))?,
                Event::Empty(child) => self.child(&mut rw, (child.into_owned(), false))?,
                other => rw.write(other)?,
            }
        }
        Ok(())
    }
}
