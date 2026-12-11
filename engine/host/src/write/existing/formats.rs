//! [`PendingFormats`]: the cell formats the `cell` ops of an existing sheet
//! lay over the formats the part has, held until the session saves.

use super::engine;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_style::Style;
use xlsx_graft_write::sheet::SheetEdit;

/// What the ops gave one cell's format.
pub(super) struct Pending {
    /// The cell format the overlay is laid over: the one a `replaceFormat` op
    /// set; `None` for the `s` the cell has in the part.
    base: Option<u32>,
    /// The styles of the ops that overlaid one, laid over each other in the
    /// order of the ops; `None` when no op overlaid a style (a replaced
    /// format alone is already in the `SheetEdit`).
    style: Option<Style>,
    /// The line of the last op that overlaid a style. It is read only when
    /// `style` is `Some`, so `replace` gives it 0.
    line: u64,
}

/// The cells whose format an op replaced or overlaid, by cell. A cell takes
/// one entry however many ops name it, so the memory held is in proportion to
/// the number of the cells and the styles they were given.
#[derive(Default)]
pub(super) struct PendingFormats {
    cells: BTreeMap<CellRef, Pending>,
}

impl PendingFormats {
    /// Holds the cell format `format` that an op replaced the format of `at`
    /// with: the styles earlier ops laid over the cell are discarded.
    pub(super) fn replace(&mut self, at: CellRef, format: u32) {
        let pending = Pending {
            base: Some(format),
            style: None,
            line: 0,
        };
        self.cells.insert(at, pending);
    }

    /// Holds `style`, which the op on line `line` laid over the format of
    /// `at`, over the styles earlier ops laid over it.
    pub(super) fn overlay(&mut self, at: CellRef, style: &Style, line: u64) {
        let pending = self.cells.entry(at).or_insert(Pending {
            base: None,
            style: None,
            line,
        });
        let laid = pending.style.as_ref();
        pending.style = Some(laid.map_or(style.clone(), |old| old.overlaid_by(style)));
        pending.line = line;
    }

    /// The last row of the cells an op replaced or overlaid the format of, 0
    /// for none: `SheetEdit::last_row` does not count a cell whose format
    /// `PendingFormats` holds until the session saves.
    pub(super) fn last_row(&self) -> u32 {
        let last = self.cells.keys().next_back();
        last.map_or(0, |at| at.row())
    }

    /// Gives `edit` the cell format of each cell that an op overlaid a style
    /// on, in the order of the cells (by row, then by column): the format the
    /// styles make when laid over the cell's base (the format a `replaceFormat`
    /// set, or the `s` the part has, 0 for a cell it lacks), added to the
    /// styles part when it has none equal. The `s` of the cells in the part is
    /// read once, as the part was when `edit` was opened. `open` names the line
    /// of each overlay for a refusal.
    ///
    /// # Errors
    ///
    /// The `Stop` of the first overlay the styles part refuses, or of reading
    /// the part again.
    pub(super) fn resolve<R: Read + Seek>(
        self,
        edit: &mut SheetEdit,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<(), Stop> {
        // A cell with no base is one that only `overlay` made, so it has a style.
        let of_part: BTreeSet<CellRef> = (self.cells.iter())
            .filter(|(_, pending)| pending.base.is_none())
            .map(|(at, _)| *at)
            .collect();
        let formats = edit.part_cell_formats(open.package, &of_part);
        let formats = formats.map_err(Stop::from)?;
        for (at, pending) in self.cells {
            let Some(style) = pending.style else {
                continue;
            };
            let part_format = formats.get(&at).copied().unwrap_or(0);
            open.line = pending.line;
            let format = styles.overlay(pending.base.unwrap_or(part_format), &style, open)?;
            engine(edit.set_cell_style(at, format))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
