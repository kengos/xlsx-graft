//! [`RuleList`]: the rules of one list of a worksheet (that of SpreadsheetML
//! itself or that of the x14 extension): those the part has, known by their
//! position and ranges, and those a call added, held as XML.
//! `rule_list/stream.rs` writes a list of the part.

mod stream;

pub(super) use stream::{AddedForm, leave_out};

use crate::error::WriteError;
use crate::sheet::element_spool::ElementSpool;
use crate::sheet::follow::Follower;
use crate::sheet::rule_ranges::RuleRanges;
use crate::sheet::{CellRange, Sqref};
use crate::structure::SheetChanges;
use std::io::Write;
use xlsx_graft_spool::SpoolFactory;

/// Where the element of a rule added lies in the spool.
#[derive(Debug, Clone, Copy)]
struct Place {
    offset: u64,
    length: u64,
}

/// The rules of one list.
#[derive(Debug)]
pub(super) struct RuleList {
    part: RuleRanges,
    added: RuleRanges,
    spool: ElementSpool,
    /// The element of each rule of `added`, removed ones included.
    places: Vec<Place>,
    /// The renames and deletes to apply to the marked formulas of the rules
    /// added. `None` when the caller gave none.
    changes: Option<SheetChanges>,
}

/// The positions of the rules of a list that a range holds, in the part and in
/// the rules added.
#[derive(Debug, Default)]
pub(super) struct Inside {
    part: Vec<usize>,
    added: Vec<usize>,
}

impl Inside {
    pub(super) fn is_empty(&self) -> bool {
        self.part.is_empty() && self.added.is_empty()
    }
}

impl RuleList {
    /// The list of the rules `part` of the part.
    pub(super) fn new(part: RuleRanges) -> Self {
        Self {
            part,
            added: RuleRanges::default(),
            spool: ElementSpool::new(),
            places: Vec::new(),
            changes: None,
        }
    }

    /// Has [`write_added`](Self::write_added) apply `changes` to the marked
    /// formulas.
    pub(super) fn follow(&mut self, changes: SheetChanges) {
        self.changes = Some(changes);
    }

    /// How many rules the list holds now.
    pub(super) fn count(&self) -> usize {
        self.part.len().saturating_add(self.added.len())
    }

    /// Whether the list written differs from that of the part.
    pub(super) fn changed(&self) -> bool {
        self.part.any_removed() || self.added.len() > 0
    }

    /// Whether the part's list has more ranges than are held.
    pub(super) fn over(&self) -> bool {
        self.part.over()
    }

    /// Whether `more` ranges fit in the list.
    pub(super) fn room(&self, more: usize) -> bool {
        self.added
            .room(self.part.range_count().saturating_add(more))
    }

    /// As [`RuleRanges::overlap`], the part's rules first.
    pub(super) fn overlap(&mut self, ranges: &[CellRange]) -> Option<(CellRange, CellRange)> {
        self.part
            .overlap(ranges)
            .or_else(|| self.added.overlap(ranges))
    }

    /// As [`RuleRanges::inside`], the part's rules first.
    pub(super) fn inside(&mut self, range: CellRange) -> Result<Inside, CellRange> {
        Ok(Inside {
            part: self.part.inside(range)?,
            added: self.added.inside(range)?,
        })
    }

    /// Removes the rules [`inside`](Self::inside) gave.
    pub(super) fn remove(&mut self, inside: &Inside) {
        self.part.remove(&inside.part);
        self.added.remove(&inside.added);
    }

    /// Adds the rule of `sqref` written as `element`, which starts with `<`
    /// and the element's name.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage fails; the rule is then
    /// not added.
    pub(super) fn add(
        &mut self,
        sqref: &Sqref,
        element: &[u8],
        spools: &mut dyn SpoolFactory,
        spill_at: u64,
    ) -> Result<(), WriteError> {
        let offset = self.spool.len();
        self.spool.push(element, spools, spill_at)?;
        self.places.push(Place {
            offset,
            length: element.len() as u64,
        });
        self.added.push(sqref);
        Ok(())
    }

    /// Writes the elements of the rules added, each with the declarations of
    /// `form` after its name, and each marked formula as a [`Follower`]
    /// writes it.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage cannot be read,
    /// [`WriteError::Io`] when writing to `out` fails, and the errors of
    /// [`Follower::finish`].
    pub(super) fn write_added(
        &mut self,
        out: &mut dyn Write,
        form: AddedForm<'_>,
    ) -> Result<(), WriteError> {
        // `<` and the name.
        let head = form.name_length as u64 + 1;
        let mut follower = Follower::new(out, self.changes.as_ref());
        let places = &self.places;
        let mut live = self
            .added
            .live()
            .filter_map(|(position, _)| places.get(position));
        let spool = &mut self.spool;
        let written = live.try_for_each(|&Place { offset, length }| {
            spool.write_range(&mut follower, offset, head)?;
            follower.write_all(form.declarations.as_bytes())?;
            spool.write_range(&mut follower, offset + head, length.saturating_sub(head))
        });
        follower.finish(written)
    }
}
