//! `note_parts`: what the parts of the notes to add need to know of the
//! workbook.

use super::StructureEdit;
use crate::notes::NoteParts;

impl StructureEdit<'_> {
    /// A [`NoteParts`] that gives sheets their notes in the edit
    /// [`apply`](Self::apply) writes to: it holds the names of the parts of the
    /// workbook that was opened. The caller makes it before `apply`, which takes
    /// the structure edit, and adds the notes after, when the sheets added have
    /// their parts.
    #[must_use]
    pub fn note_parts(&self) -> NoteParts {
        let snapshot = &self.snapshot;
        NoteParts::new(snapshot.folder(), snapshot.taken.clone(), snapshot.limits)
    }
}
