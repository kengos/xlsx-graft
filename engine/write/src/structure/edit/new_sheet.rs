//! [`NewSheet`]: the content of a sheet added without one, an empty
//! worksheet (a `sheetViews`, see [`FrozenPanes::write_sheet_views`], and an
//! empty `sheetData`) in the namespaces of the workbook.

use super::ns::{MAIN, RELATIONSHIPS, flavor};
use crate::sheet::FrozenPanes;
use crate::{PartWriter, WriteError};
use std::io::Write;

/// An empty worksheet: a `sheetViews` and an empty `sheetData`.
pub(super) struct NewSheet {
    /// Whether the workbook is Strict.
    pub(super) strict: bool,
}

impl PartWriter for NewSheet {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let at = flavor(self.strict);
        let main = MAIN.get(at).copied().unwrap_or_default();
        let rels = RELATIONSHIPS.get(at).copied().unwrap_or_default();
        write!(
            out,
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"{main}\" xmlns:r=\"{rels}\">"
        )?;
        FrozenPanes::NONE.write_sheet_views(out, "")?;
        out.write_all(b"<sheetData/></worksheet>")?;
        Ok(())
    }
}
