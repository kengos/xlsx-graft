//! [`Blank`]: the metadata part written for a workbook that has none, as
//! Excel writes it for one dynamic array's cell (`cm="1"`), and [`TYPE`], the
//! attributes of the `metadataType` of XLDAPR that [`Insert`](super::insert::Insert)
//! writes too.
//!
//! The type `XLDAPR`, the `futureMetadata` that holds its
//! `dynamicArrayProperties` (in an `ext` of `uri`
//! `{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}`) and the namespace of
//! `dynamicArrayProperties` are Excel's extension in MS-XLSX (the
//! `dynamicArrayProperties` element, CT_DynamicArrayProperties, with
//! `fDynamic` and `fCollapsed`).

use crate::{PartWriter, WriteError};
use std::io::Write;

/// The attributes of the `metadataType` of XLDAPR, as Excel writes them.
pub(super) const TYPE: &str = r#"name="XLDAPR" minSupportedVersion="120000" copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" clearFormats="1" clearComments="1" assign="1" coerce="1" cellMeta="1""#;

/// The metadata part Excel writes for a workbook whose one dynamic array's
/// cell has `cm="1"` (Transitional), byte for byte, with `{TYPE}` where the
/// attributes of the `metadataType` go ([`TYPE`]).
const BLANK: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
    r#"<metadata xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:xda="http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray">"#,
    r#"<metadataTypes count="1"><metadataType {TYPE}/></metadataTypes>"#,
    r#"<futureMetadata name="XLDAPR" count="1"><bk><extLst><ext uri="{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}"><xda:dynamicArrayProperties fDynamic="1" fCollapsed="0"/></ext></extLst></bk></futureMetadata>"#,
    r#"<cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata></metadata>"#,
);

/// Writes the new metadata part of a workbook.
pub(super) struct Blank {
    /// Whether the workbook is Strict, so the root is in the Strict
    /// namespace.
    pub(super) strict: bool,
}

impl PartWriter for Blank {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let [transitional, strict] = crate::structure::MAIN;
        let main = if self.strict { strict } else { transitional };
        let text = BLANK
            .replacen(transitional, main, 1)
            .replacen("{TYPE}", TYPE, 1);
        out.write_all(text.as_bytes())?;
        Ok(())
    }
}
