//! The content of the `tableColumns` of a table part, held as the text it is
//! written as, and written again with its `tableColumn`s in another order.

use super::{Rw, misplaced};
use crate::WriteError;
use crate::table::walk::{Misplaced, Place, Walk};
use std::io;
use xlsx_graft_xml::events::Event;
use xlsx_graft_xml::{XmlLimits, XmlRewriter};

/// A piece of the content of the `tableColumns`: a `tableColumn` with all it
/// holds, or all that is between two of them, with the end tag of the
/// `tableColumns` in the last one.
pub(super) struct Piece {
    column: bool,
    /// The piece as it is written.
    text: Vec<u8>,
}

/// The content of the `tableColumns` that starts, its end tag included.
pub(super) fn content(rw: &mut Rw<'_>, walk: &mut Walk) -> Result<Vec<Piece>, WriteError> {
    let mut buf = Vec::new();
    let mut pieces: Vec<Piece> = Vec::new();
    // Reads nothing: it writes each event as `rw` would.
    let mut out = XmlRewriter::new(io::empty(), Vec::new(), &XmlLimits::default());
    // The elements open inside the `tableColumns`.
    let mut depth = 0_usize;
    while let Some(event) = rw.next(&mut buf)? {
        let inside = depth > 0;
        let mut column = false;
        let mut last = false;
        match &event {
            Event::Start(start) | Event::Empty(start) => {
                let opened = matches!(event, Event::Start(_));
                let place = walk.enter(&rw.resolve_element(start.name()), opened);
                column = place.map_err(|Misplaced| misplaced(rw, start))? == Place::Column;
                depth = depth.saturating_add(usize::from(opened));
            }
            Event::End(_) => {
                walk.leave();
                last = !inside;
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        out.write(event)?;
        let text = out.output_mut();
        let same = |piece: &&mut Piece| inside || !(column || piece.column);
        match pieces.last_mut().filter(same) {
            Some(piece) => piece.text.append(text),
            None => pieces.push(Piece {
                column,
                text: std::mem::take(text),
            }),
        }
        if last {
            break;
        }
    }
    Ok(pieces)
}

/// The texts of `pieces` with the `tableColumn`s in the order `columns` says,
/// each in the place of the one it replaces, and what is between them where it
/// was; `None` when `columns` are not the positions of the columns, each once.
pub(super) fn moved(pieces: Vec<Piece>, columns: &[usize]) -> Option<Vec<Vec<u8>>> {
    let (mut taken, mut slots) = (Vec::new(), Vec::new());
    for piece in pieces {
        if piece.column {
            taken.push(Some(piece.text));
            slots.push(None);
        } else {
            slots.push(Some(piece.text));
        }
    }
    if taken.len() != columns.len() {
        return None;
    }
    let mut order = columns.iter();
    let texts = slots.into_iter().map(|slot| match slot {
        Some(between) => Some(between),
        None => taken.get_mut(*order.next()?)?.take(),
    });
    texts.collect()
}
