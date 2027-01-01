//! [`written`]: what is written of the links of every sheet when the session
//! saves, once no op changes the sheets any more.

use super::{PlacedLink, WrittenLink};
use crate::write::book::SheetPlace;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::structure::StructureEdit;

/// What is written of `links`, those of each sheet with its place, the sheets
/// they go to named as `structure` does.
///
/// # Errors
///
/// - `hyperlink_sheet_deleted` at the first op, in the order of the lines, whose
///   link goes to a sheet that was deleted.
/// - `Stop::Failed` for a link with no `structure`: a `hyperlink` op opens it, so
///   a link without one is a mistake of the engine, and it is not left out
///   without a word.
pub(in super::super) fn written(
    links: Vec<(SheetPlace, Vec<PlacedLink>)>,
    structure: Option<&StructureEdit<'_>>,
) -> Result<Vec<(SheetPlace, Vec<WrittenLink>)>, Stop> {
    let Some(structure) = structure else {
        let missing = "a link cannot be added: no op opened the structure of the workbook";
        let held = links.iter().any(|(_, links)| !links.is_empty());
        return if held {
            Err(Stop::io(missing.to_owned()))
        } else {
            Ok(Vec::new())
        };
    };
    let sheets = structure.names_by_key();
    let all = links.iter().flat_map(|(_, links)| links);
    let lost = all.filter(|link| link.is_lost(&sheets));
    if let Some(line) = lost.map(|link| link.line).min() {
        let reason = OpRefusal::HyperlinkSheetDeleted;
        let pointer = "/target/sheet";
        return Err(Stop::refused(line, "hyperlink", pointer, reason, ""));
    }
    let written = |links: Vec<PlacedLink>| {
        let links = links.into_iter().map(|link| link.written(&sheets));
        links.collect()
    };
    Ok((links.into_iter())
        .map(|(place, links)| (place, written(links)))
        .collect())
}

#[cfg(test)]
mod tests;
