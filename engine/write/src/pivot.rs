//! [`PivotRefresh`]: sets `refreshOnLoad="1"` on the pivot cache definitions
//! whose data is on worksheets that changed, so Excel reads the cache again
//! when it opens the workbook and the pivot tables show the new data.
//!
//! What is set is the `refreshOnLoad` attribute of the root element
//! `pivotCacheDefinition` of a pivot cache definition part (ECMA-376-1:2016
//! §18.10.1.67), found by its media type. It is set on a part whose
//! `cacheSource/worksheetSource` (ECMA-376-1:2016 §18.10.1.101) is based on
//! one of the worksheets given to [`apply`](PivotRefresh::apply), by the
//! rules of [`PivotRefresh`]. Nothing else of the part is written again.
//!
//! - **`pivot/sources.rs`**: the sheets, tables and defined names of the
//!   workbook, and which sheets, by their position in the workbook, a
//!   `worksheetSource` is based on.
//! - **`pivot/scan.rs`**: a pivot cache definition read to its end, for its
//!   `refreshOnLoad` and its `worksheetSource`.
//! - **`pivot/retag.rs`**: the rewriter that sets `refreshOnLoad`.

mod retag;
mod scan;
mod sources;
#[cfg(test)]
mod tests;

use crate::structure::PIVOT_CACHE;
use crate::structure::model::Workbook;
use crate::{PackageEdit, WriteError, WriteLimits};
use retag::Retag;
use scan::{Scanned, scan};
use sources::Sources;
use std::collections::BTreeSet;
use std::io::{BufReader, Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Package, PartName, Presence};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader};

/// Sets `refreshOnLoad="1"` on the pivot cache definitions whose data is on
/// worksheets that changed.
///
/// [`open`](Self::open) reads the workbook as `Workbook::read` does, and
/// [`apply`](Self::apply) gives `PackageEdit::replace` a rewriter for each
/// pivot cache definition part that is based on one of the worksheets given.
/// A cache definition is based on a worksheet when its first `worksheetSource`
/// child of a `cacheSource` child of the root has no `r:id` (with one, the
/// data is in another workbook: not set), and one of these holds:
///
/// - (a) it has a `name`. The `name` is read as the defined name scoped to the
///   sheet named by its `sheet` (when it has a `sheet` and that sheet has such
///   a name), else as the defined name of the workbook, else as the table
///   whose `name` or `displayName` it is. A defined name names the worksheets
///   of its formula (every worksheet from the first to the last of a 3-D
///   reference); a formula that is malformed, names a sheet of another
///   workbook, or only names another defined name names none, since a defined
///   name is not followed. A table names the worksheet whose relationships
///   target the table's part.
/// - (b) it has no `name` and has a `sheet`, which names that worksheet.
///
/// The names of sheets, defined names and tables, and the `name` and `sheet`
/// of the `worksheetSource`, are compared with their `_xHHHH_` escapes undone
/// and without regard to letter case. When a scope has several definitions of
/// one name, the last is used, as Excel keeps only the last (MS-OI29500 on
/// §18.2.5, note n). A part whose root is not `pivotCacheDefinition`
/// of the main namespace (Transitional or Strict, with a prefix or not), whose
/// XML is not well formed, or whose zip entry cannot be read is not set and
/// gives no diagnostic or error. A root whose `refreshOnLoad` is already `1`
/// or `true` is not given to `PackageEdit::replace`, so the package's
/// compressed bytes of the part are copied unchanged.
///
/// Which caches are set is decided by reading the parts of the package as it
/// was opened, with the names the workbook had then, so a rename by
/// `StructureEdit` does not change it. Call [`apply`](Self::apply) after
/// `StructureEdit::apply` on the same `PackageEdit`: the rewriter writes only
/// the root's `refreshOnLoad` and `StructureEdit`'s rewriter only
/// `worksheetSource`'s `sheet`, so either order writes the same part. The
/// rewriters run in the order of the `replace` calls.
///
/// `worksheetSource`'s `ref` is never widened: rows appended below it are not
/// in the range the cache reads, so a pivot table does not count them
/// (widening the range is the work of the template that has the table).
///
/// The memory is in proportion to the number of sheets and tables of the
/// workbook, the relationships of its sheets and its defined names, with at
/// most about half the number of sheets in ranges for each defined name (and,
/// while one formula is read, in proportion to the length of the formula); it
/// does not depend on the number of rows, and each pivot cache definition is
/// read as a stream. `apply` takes at most as many range checks as the number
/// of pivot cache definitions times the number of sheets.
#[derive(Debug)]
pub struct PivotRefresh {
    sources: Sources,
    limits: WriteLimits,
}

impl PivotRefresh {
    /// Reads the workbook of `package` as [`Workbook::read`] does, under the
    /// XML limits of `limits`, pushing each problem found in `diagnostics`.
    /// `Ok(None)` when `Workbook::read` gives `None`: the workbook cannot be
    /// read whole, and the problem is already pushed.
    ///
    /// # Errors
    ///
    /// [`WriteError::Io`] when reading the package fails.
    pub fn open<R: Read + Seek>(
        package: &mut Package<R>,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Option<Self>, WriteError> {
        let Some(workbook) = Workbook::read(package, limits, diagnostics)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            sources: Sources::new(package, &workbook),
            limits: *limits,
        }))
    }

    /// Gives `edit` a rewriter for each pivot cache definition part that is
    /// based on one of the worksheet parts `sheets` (the key
    /// `SheetEdit::open` takes), as the documentation of `PivotRefresh` says, and
    /// returns the names of those parts, in the order of the package's parts.
    /// A part in `sheets` that is not a sheet of the workbook (or not a part
    /// of the package) is based on by no cache and is not an error. A part
    /// `StructureEdit::apply` removed with a deleted sheet is left out.
    ///
    /// # Errors
    ///
    /// [`WriteError::Io`] when reading the package fails, or the error of
    /// `PackageEdit::replace` other than [`WriteError::PartMissing`].
    pub fn apply<R: Read + Seek>(
        self,
        edit: &mut PackageEdit<'_, R>,
        sheets: &[PartName],
    ) -> Result<Vec<PartName>, WriteError> {
        let package = edit.package_mut();
        let found = sheets.iter().map(|name| package.find(name));
        let parts: BTreeSet<usize> = found
            .filter_map(|found| match found {
                Presence::Part(index) => Some(index),
                _ => None,
            })
            .collect();
        let wanted = self.sources.positions_of(&parts);
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let caches: Vec<(usize, PartName)> = (package.parts().iter().enumerate())
            .filter(|(_, part)| {
                (part.content_type()).is_some_and(|kind| kind.essence() == PIVOT_CACHE)
            })
            .map(|(index, part)| (index, part.name().clone()))
            .collect();
        let mut marked = Vec::new();
        for (index, name) in caches {
            let Some(scanned) = read(edit, index, &self.limits)? else {
                continue;
            };
            let based = (scanned.source.as_ref())
                .is_some_and(|source| self.sources.is_based_on(source, &wanted));
            if scanned.already || !based {
                continue;
            }
            let rewriter = Retag {
                limits: self.limits,
            };
            let replaced = edit.replace(&name, Box::new(rewriter));
            // `StructureEdit::apply` removed the part of a deleted sheet, so
            // `replace` returns `PartMissing`.
            if matches!(replaced, Err(WriteError::PartMissing { .. })) {
                continue;
            }
            replaced?;
            marked.push(name);
        }
        Ok(marked)
    }
}

/// What the pivot cache definition at `index` of the package of `edit` holds,
/// read to its end as a stream. `None` when it cannot be read as a cache
/// definition: it is not one, its XML is refused, or its zip entry is damaged
/// (the diagnostic the zip reader pushes for that is not kept).
///
/// # Errors
///
/// [`WriteError::Io`] for a failure of the host.
fn read<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    index: usize,
    limits: &WriteLimits,
) -> Result<Option<Scanned>, WriteError> {
    let mut diagnostics = Diagnostics::new();
    let Some(entry) = edit.package_mut().open_part(index, &mut diagnostics)? else {
        return Ok(None);
    };
    let mut reader = XmlStreamReader::new(BufReader::new(entry), &limits.xml);
    let scanned = scan(&mut reader);
    let stopped = reader.get_ref().get_ref().is_stopped();
    let error = match scanned {
        Ok(scanned) => return Ok(scanned),
        Err(XmlStreamError::Invalid(_)) => return Ok(None),
        Err(error) => error,
    };
    // A failure of the zip reader that refused the entry has its diagnostic
    // already; any other is one of the host.
    if stopped { Ok(None) } else { Err(error.into()) }
}
