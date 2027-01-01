//! The links the `hyperlink` ops add to a sheet: [`Link`] is one, its
//! destination looked up in the workbook (`links/resolved.rs`), and
//! [`HeldLinks`] holds those of a sheet, each under its range so that a later
//! op takes the place of an earlier one, until the session saves. Then
//! [`HeldLinks::placed`] refuses a link that shares a cell with another, and
//! [`PlacedLink::written`] says what is written of each, once the sheets have
//! their last names.

mod resolved;
mod size;
mod written;

use super::stop::Stop;
use std::collections::BTreeMap;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, Hyperlink, overlap_indices};
use xlsx_graft_write::structure::{SheetKey, StructureEdit, link_location};

pub(super) use resolved::{Refused, resolved};
pub(super) use size::of_relationships;
pub(super) use written::written;

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Goes {
    /// To a URL.
    Url(String),
    /// To cells of a sheet, whatever its name becomes.
    Cells(SheetKey, CellRange),
    /// To a defined name.
    Name(String),
}

/// A link to add to a sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Link {
    pub(super) range: CellRange,
    goes: Goes,
    tooltip: Option<String>,
    /// What the link takes of the bytes a session holds for its links.
    pub(super) bytes: usize,
}

impl Link {
    /// Whether the link has a relationship of the sheet.
    pub(super) fn is_external(&self) -> bool {
        matches!(self.goes, Goes::Url(_))
    }
}

/// The target of the relationship of a link to `url` and its `location`, what is
/// after the `#` of it; a URL with nothing there is the target as it is.
fn parts(url: &str) -> (&str, Option<&str>) {
    match url.split_once('#') {
        Some((target, location)) if !location.is_empty() => (target, Some(location)),
        _ => (url, None),
    }
}

/// The links the ops added to a sheet, by their ranges: from the top row of the
/// sheet down and, in a row, from the left.
#[derive(Default)]
pub(super) struct HeldLinks {
    /// Each with the line of its op.
    links: BTreeMap<CellRange, (u64, Link)>,
}

/// A link of a sheet when the session saves it.
pub(super) struct PlacedLink {
    /// The line of its op.
    pub(super) line: u64,
    link: Link,
}

/// What is written of a link.
pub(super) struct WrittenLink {
    /// The element, without the `Id` of its relationship.
    pub(super) element: Hyperlink,
    /// The target of the relationship it needs.
    pub(super) target: Option<String>,
}

impl HeldLinks {
    /// Holds `link`, the op on line `line`, in place of one of the same range.
    pub(super) fn hold(&mut self, line: u64, link: Link) {
        self.links.insert(link.range, (line, link));
    }

    /// How many links are held.
    pub(super) fn count(&self) -> usize {
        self.links.len()
    }

    /// What the links held take in all.
    pub(super) fn bytes(&self) -> usize {
        self.links.values().map(|(_, link)| link.bytes).sum()
    }

    /// What the link of `range` takes, when one is held.
    pub(super) fn bytes_at(&self, range: CellRange) -> Option<usize> {
        self.links.get(&range).map(|(_, link)| link.bytes)
    }

    /// The links in the order they are written. `had` is the ranges of the links
    /// that the workbook had and no op replaced.
    ///
    /// # Errors
    ///
    /// `hyperlink_overlap` at the later op of two links that share a cell, with
    /// the range of the other.
    pub(super) fn placed(self, had: &[CellRange]) -> Result<Vec<PlacedLink>, Stop> {
        let mut given: Vec<(u64, CellRange)> = (self.links.iter())
            .map(|(range, (line, _))| (*line, *range))
            .collect();
        given.sort_by_key(|(line, _)| *line);
        let (lines, ranges): (Vec<u64>, Vec<CellRange>) = given.into_iter().unzip();
        if let Some(stop) = overlap(had, &ranges, &lines) {
            return Err(stop);
        }
        let links = self.links.into_values();
        Ok(links
            .map(|(line, link)| PlacedLink { line, link })
            .collect())
    }
}

/// The refusal of the first two links that share a cell: one of `ranges`, whose
/// ops are on `lines`, in their order, and another of them or of `had`.
fn overlap(had: &[CellRange], ranges: &[CellRange], lines: &[u64]) -> Option<Stop> {
    let (later, earlier) = overlap_indices(had, ranges)?;
    let line = lines.get(later.checked_sub(had.len())?)?;
    let other = had.iter().chain(ranges).nth(earlier)?.reference();
    let reason = OpRefusal::HyperlinkOverlap;
    Some(Stop::refused(*line, "hyperlink", "/range", reason, &other))
}

impl PlacedLink {
    /// Whether the link goes to a sheet that `structure` has no more.
    pub(super) fn is_lost(&self, structure: &StructureEdit<'_>) -> bool {
        match self.link.goes {
            Goes::Cells(sheet, _) => structure.sheet_name(sheet).is_none(),
            Goes::Url(_) | Goes::Name(_) => false,
        }
    }

    /// What is written of the link, its sheet named as `structure` does now.
    pub(super) fn written(self, structure: &StructureEdit<'_>) -> WrittenLink {
        let Link {
            range,
            goes,
            tooltip,
            ..
        } = self.link;
        let (location, target) = match goes {
            Goes::Name(name) => (Some(name), None),
            Goes::Cells(sheet, cells) => {
                let sheet = structure.sheet_name(sheet);
                (sheet.map(|sheet| link_location(sheet, cells)), None)
            }
            Goes::Url(mut url) => {
                let (target, location) = parts(&url);
                let (target, location) = (target.len(), location.map(str::to_owned));
                url.truncate(target);
                (location, Some(url))
            }
        };
        WrittenLink {
            element: Hyperlink {
                range,
                relationship_id: None,
                location,
                tooltip,
            },
            target,
        }
    }
}
