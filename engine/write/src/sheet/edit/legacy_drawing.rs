//! The `legacyDrawing` of the part, which names the VML part that draws the
//! notes and the form controls of the sheet, and the one a `SheetEdit` gives a
//! part that has none.

use super::SheetEdit;
use super::relationship_numbers::Via;
use crate::sheet::id_prefix::IdPrefix;
use crate::sheet::legacy_drawing::write_legacy_drawing;
use std::io::{self, Write};

/// The `legacyDrawing` the part had, and the one added.
#[derive(Debug)]
pub(super) struct LegacyDrawingEdit {
    /// What the `r:id` of the `legacyDrawing` names: [`Via::Unknown`] when the
    /// root has more than one, and `None` when it has none.
    pub(super) held: Option<Via>,
    /// The relationship `Id` of the one added.
    added: Option<String>,
}

impl LegacyDrawingEdit {
    /// `held` is what the `legacyDrawing` of the part names.
    pub(super) fn new(held: Option<Via>) -> Self {
        Self { held, added: None }
    }

    /// Whether a call gave the part a `legacyDrawing`.
    pub(super) fn changed(&self) -> bool {
        self.added.is_some()
    }

    /// Writes the `legacyDrawing` added.
    pub(super) fn write_new(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        id: &IdPrefix,
    ) -> io::Result<()> {
        let mut added = self.added.iter();
        added.try_for_each(|value| write_legacy_drawing(out, prefix, id, value))
    }
}

impl SheetEdit {
    /// Gives the sheet a `legacyDrawing` of the relationship `relationship_id`
    /// of the sheet, the `Id` that [`NoteParts::add`](crate::notes::NoteParts::add)
    /// returned for a VML part it added, in place of the one the part has.
    ///
    /// [`NoteParts::add`](crate::notes::NoteParts::add) returns one only for a
    /// sheet whose part has no `legacyDrawing`. A part with one in an
    /// `mc:AlternateContent` is refused ([`apply`](Self::apply)).
    pub fn set_legacy_drawing(&mut self, relationship_id: String) {
        self.legacy_drawing.added = Some(relationship_id);
    }
}
