//! The names of the styles a session declared.

use super::fields::OpFault;
use std::collections::BTreeMap;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::Style;

/// The styles declared so far, by name. A name is compared as written, letter
/// case included. Declaring a style changes nothing in the workbook.
#[derive(Default)]
pub(super) struct Styles {
    by_name: BTreeMap<String, Style>,
}

impl Styles {
    /// Declares `style` as `name`; `style_name_taken` when an earlier op
    /// declared `name`.
    pub(super) fn declare(&mut self, name: &str, style: Style) -> Result<(), OpFault> {
        if self.by_name.contains_key(name) {
            return Err(OpFault::at(OpReason::StyleNameTaken, "/name", ""));
        }
        self.by_name.insert(name.to_owned(), style);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
