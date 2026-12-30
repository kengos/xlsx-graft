//! [`DefinedName`]: a `definedName` of the workbook part (ECMA-376-1:2016
//! §18.2.5 and §18.2.6), and [`walk`], which reads them one at a time
//! (`scan.rs`).

mod scan;

use crate::FormulaText;
use std::ops::ControlFlow;
use xlsx_graft_diagnostics::{Diagnostics, Location};
use xlsx_graft_xml::XmlLimits;

/// A `definedName` of the workbook part, as the part states it: nothing
/// about its name or its formula is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinedName {
    /// Its `name`, its `_xHHHH_` escapes undone; empty when it has none.
    pub name: String,
    /// Where the name applies, as its `localSheetId` says.
    pub scope: NameScope,
    /// Its formula, empty when the element holds no text; `None` when the
    /// element holds another element, so its text may not be the whole
    /// formula.
    pub formula: Option<FormulaText>,
    /// Whether its `hidden` is a true `xsd:boolean`.
    pub hidden: bool,
}

/// Where a defined name applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameScope {
    /// The whole workbook: the element has no `localSheetId`.
    Book,
    /// One sheet: its `localSheetId`, not checked against the sheets the
    /// workbook has.
    Sheet(u32),
    /// The `localSheetId` is not an `xsd:unsignedInt`.
    Unreadable,
}

/// Passes to `each`, in order, each `definedName` of the `definedNames` of
/// the root `workbook` of `bytes`, all three in the root's SpreadsheetML
/// namespace, a formula kept up to `max_formula` bytes. `true` when the
/// part is read to its end or `each` breaks; `false` when reading stops at
/// a problem in the XML, pushed at `location`.
pub(crate) fn walk(
    bytes: &[u8],
    limits: &XmlLimits,
    max_formula: usize,
    location: Location,
    diagnostics: &mut Diagnostics,
    each: &mut dyn FnMut(DefinedName) -> ControlFlow<()>,
) -> bool {
    match scan::scan(bytes, limits, max_formula, each) {
        Ok(()) => true,
        Err(diagnostic) => {
            diagnostics.push(diagnostic, location);
            false
        }
    }
}
