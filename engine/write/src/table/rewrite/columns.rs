//! The content of the `tableColumns` of a table part, held and written again
//! with its `tableColumn`s in another order.

use super::{Rw, misplaced};
use crate::WriteError;
use crate::table::walk::{Misplaced, Place, Walk};
use xlsx_graft_xml::events::Event;

/// A piece of the content of the `tableColumns`: a `tableColumn` with all it
/// holds, or an event between two of them, with the end tag of the
/// `tableColumns` last.
pub(super) struct Piece {
    column: bool,
    events: Vec<Event<'static>>,
}

/// The content of the `tableColumns` that starts, its end tag included.
pub(super) fn content(rw: &mut Rw<'_>, walk: &mut Walk) -> Result<Vec<Piece>, WriteError> {
    let mut buf = Vec::new();
    let mut pieces: Vec<Piece> = Vec::new();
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
        let event = event.into_owned();
        match pieces.last_mut().filter(|_| inside) {
            Some(piece) => piece.events.push(event),
            None => pieces.push(Piece {
                column,
                events: vec![event],
            }),
        }
        if last {
            break;
        }
    }
    Ok(pieces)
}

/// The events of `pieces` with the `tableColumn`s in the order `columns` says,
/// each in the place of the one it replaces, and what is between them where it
/// was; `None` when `columns` are not the positions of the columns, each once.
pub(super) fn moved(pieces: Vec<Piece>, columns: &[usize]) -> Option<Vec<Event<'static>>> {
    let (mut taken, mut slots) = (Vec::new(), Vec::new());
    for piece in pieces {
        if piece.column {
            taken.push(Some(piece.events));
            slots.push(None);
        } else {
            slots.push(Some(piece.events));
        }
    }
    if taken.len() != columns.len() {
        return None;
    }
    let mut order = columns.iter();
    let mut events = Vec::new();
    for slot in slots {
        let piece = match slot {
            Some(between) => between,
            None => taken.get_mut(*order.next()?)?.take()?,
        };
        events.extend(piece);
    }
    Some(events)
}
