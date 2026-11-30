//! The metadata part of a workbook (`xl/metadata.xml`, ECMA-376-1:2016 §18.9):
//! [`dynamic_array`] gives a package what the cell of a dynamic array's
//! formula refers to with its `cm` attribute, adding the part when the
//! workbook has none and the entries it lacks when it has one.
//!
//! - **`metadata/scan.rs`**: the part read as a stream, for the numbers
//!   it already has and where the missing entries go.
//! - **`metadata/insert.rs`**: the rewriter that adds them.
//! - **`metadata/blank.rs`**: the part written for a workbook that has none.

mod blank;
mod insert;
mod scan;
#[cfg(test)]
mod tests;

use crate::structure::model::Workbook;
use crate::{Link, LinkSource, PackageEdit, WriteError, WriteLimits};
use blank::Blank;
use insert::Insert;
use scan::{Found, scan};
use std::io::{BufReader, Read, Seek};
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, PartName, Relationship, Target};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader};

/// The name of the metadata type of a dynamic array (`XLDAPR`) and of the
/// `futureMetadata` that holds its properties. Both are Excel's extension
/// in MS-XLSX (`dynamicArrayProperties`, CT_DynamicArrayProperties).
const TYPE_NAME: &str = "XLDAPR";

/// The namespace of `dynamicArrayProperties` (MS-XLSX, CT_DynamicArrayProperties).
const XDA: &str = "http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray";

/// The `Type` of the relationship from the workbook part to the metadata
/// part, Transitional then Strict (ECMA-376-4:2016 and ECMA-376-1:2016
/// §12.3.10).
const KINDS: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/sheetMetadata",
];

/// The media type of a metadata part.
const MEDIA: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml";

/// The name of the part [`dynamic_array`] adds, in the folder of the workbook
/// part.
const NEW_PART: &str = "metadata.xml";

/// Gives `edit` the metadata the cells of dynamic array formulas refer to
/// with their `cm` attribute, and returns the number to write as that `cm`:
/// use it as the `metadata` of every
/// [`FormulaKind::DynamicArray`](xlsx_graft_cell::FormulaKind::DynamicArray)
/// of the workbook's cells.
///
/// The number is counted from 1, and is at most 2147483647. MS-OI29500
/// on ECMA-376-1:2016 §18.3.1.4, note a, says that ECMA-376-1:2016 counts
/// `@cm` from 0 and that Office reads the `cellMetadata` as counted from 1;
/// this follows Office. Note d of that section says Office requires `cm`
/// below 2147483648, and MS-OI29500 on ECMA-376-1:2016 §18.9.15 says the
/// same of the `t` of an `rc`, so a part whose numbers would pass
/// 2147483647 is refused (see the errors).
///
/// The workbook is read as [`Workbook::read`] does, and the part its first
/// `sheetMetadata` relationship (Transitional or Strict) targets inside the
/// package is the metadata part.
///
/// - **No such relationship**: `metadata.xml` is added in the folder of the
///   workbook part, with a relationship from it of the workbook's flavor and
///   an `Override` of the sheet metadata media type. Its content is the part
///   Excel writes for a dynamic array (Strict in the Strict namespace), and
///   the number is 1.
/// - **The part holds the XLDAPR type, its future metadata and a cell
///   metadata `bk`**: it has a `metadataType` named `XLDAPR`, a
///   `futureMetadata` named `XLDAPR` with a `bk` that holds a
///   `dynamicArrayProperties` (namespace
///   `http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray`)
///   whose `fDynamic` is `1` or `true` and `fCollapsed` is not, and a
///   `cellMetadata` with a `bk` whose one child is an `rc` of that type's `t`
///   (from 1) and that `bk`'s `v` (from 0). The part is not written again
///   (its compressed bytes are copied), and the number is the position of
///   that cell `bk`, from 1.
/// - **The part lacks something**: it is written again with what is missing
///   added, and everything else as it was. The type is added at the end of
///   `metadataTypes`, the `bk` at the end of the `futureMetadata`, the `bk`
///   at the end of the `cellMetadata`, and an element the part has none of is
///   added whole, in the order of the schema. The `count` of an element added
///   to is written again when it has one. Only the first `metadataTypes`, the
///   first `futureMetadata` of XLDAPR and the first `cellMetadata`, children
///   of the root in the main namespace (Transitional or Strict, with a prefix
///   or not), are read, each `bk` is matched with the `t` and `v` found
///   before it, and what is added has the root's prefix.
///
/// Call it once for one edit: a second call, on the same `PackageEdit`, adds
/// the same entries again. The part is written when
/// [`PackageEdit::finish`] runs.
///
/// `Ok(None)` when [`Workbook::read`] gives `None`: the workbook cannot be
/// read whole, and the problem is in `diagnostics`.
///
/// # Errors
///
/// [`WriteError::MetadataUnreadable`] when the relationships of the workbook
/// part of the `sheetMetadata` type all target outside the package, or the
/// part cannot be read: its zip entry is damaged or in a form the reader
/// does not read, its XML is not well formed or past the XML limits, its root
/// is not `metadata` of the main namespace, or the number of the type, of the
/// future metadata's `bk` or of the cell's `bk` would pass 2147483647.
/// The errors of [`PackageEdit::add`] for the part added, such as
/// [`WriteError::PartExists`] when the package has an entry named
/// `metadata.xml` in the workbook's folder that no relationship of the
/// workbook names, and of [`PackageEdit::replace`], such as
/// [`WriteError::PartMissing`] when the edit removed the part.
pub fn dynamic_array<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    limits: &WriteLimits,
    diagnostics: &mut Diagnostics,
) -> Result<Option<NonZeroU32>, WriteError> {
    let Some(workbook) = Workbook::read(edit.package_mut(), limits, diagnostics)? else {
        return Ok(None);
    };
    let found = match target(edit, &workbook)? {
        Some((index, name)) => update(edit, index, &name, limits)?,
        None => add(edit, &workbook)?,
    };
    Ok(Some(found))
}

/// The part the workbook's first `sheetMetadata` relationship targets inside
/// the package, as its index in `Package::parts` and its name; `None` when
/// there is no such relationship.
///
/// # Errors
///
/// [`WriteError::MetadataUnreadable`] when the relationships of the type
/// target outside the package only.
fn target<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    workbook: &Workbook,
) -> Result<Option<(usize, PartName)>, WriteError> {
    let parts = edit.package_mut().parts();
    let of_kind: Vec<&Relationship> = (workbook.relationships().iter())
        .filter(|relationship| KINDS.contains(&relationship.rel_type()))
        .collect();
    let internal = of_kind
        .iter()
        .find_map(|relationship| match relationship.target() {
            Target::Internal(index) => parts.get(*index).map(|part| (*index, part.name().clone())),
            Target::External(_) => None,
        });
    let external = of_kind
        .iter()
        .find_map(|relationship| match relationship.target() {
            Target::External(target) => Some(target.clone()),
            Target::Internal(_) => None,
        });
    match (internal, external) {
        (Some(found), _) => Ok(Some(found)),
        (None, Some(name)) => Err(WriteError::MetadataUnreadable { name }),
        (None, None) => Ok(None),
    }
}

/// Reads the part `name` (the entry `index`) and, when it lacks something,
/// has `edit` write it again with it added. Returns the number of the cell's
/// `bk`.
fn update<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    index: usize,
    name: &PartName,
    limits: &WriteLimits,
) -> Result<NonZeroU32, WriteError> {
    let unreadable = || WriteError::MetadataUnreadable {
        name: name.to_string(),
    };
    let found = read(edit, index, limits)?.ok_or_else(unreadable)?;
    if let Some(plan) = found.plan {
        let limits = *limits;
        edit.replace(name, Box::new(Insert { plan, limits }))?;
    }
    Ok(found.number)
}

/// What the part at `index` of the package of `edit` holds, read to its end as
/// a stream. `None` when it cannot be read as a metadata part: its XML is
/// refused, its root is not `metadata`, a number would pass 2147483647, or
/// its zip entry is damaged (the diagnostic the zip reader pushes for that
/// is not kept).
///
/// # Errors
///
/// [`WriteError::Io`] for a failure of the host.
fn read<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    index: usize,
    limits: &WriteLimits,
) -> Result<Option<Found>, WriteError> {
    let mut diagnostics = Diagnostics::new();
    let Some(entry) = edit.package_mut().open_part(index, &mut diagnostics)? else {
        return Ok(None);
    };
    let mut reader = XmlStreamReader::new(BufReader::new(entry), &limits.xml);
    let scanned = scan(&mut reader);
    let stopped = reader.get_ref().get_ref().is_stopped();
    let error = match scanned {
        Ok(found) => return Ok(found),
        Err(XmlStreamError::Invalid(_)) => return Ok(None),
        Err(error) => error,
    };
    // The zip reader stopped the entry (`is_stopped`), so the error is the
    // entry's, not the host's; any other error is the host's.
    if stopped { Ok(None) } else { Err(error.into()) }
}

/// Adds `metadata.xml` in the folder of the workbook part, with a
/// relationship to it from the workbook part. Returns 1, the number of the
/// cell's `bk` in the part.
fn add<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    workbook: &Workbook,
) -> Result<NonZeroU32, WriteError> {
    let book = (edit.package_mut().parts().get(workbook.part())).map(|part| part.name().clone());
    let book = built(book.ok_or(()), NEW_PART)?;
    let folder = (book.as_str().rsplit_once('/')).map_or("", |(folder, _)| folder);
    let path = format!("{folder}/{NEW_PART}");
    let name = built(PartName::parse(&path), &path)?;
    let media = built(ContentType::parse(MEDIA).ok_or(()), MEDIA)?;
    let [transitional, strict] = KINDS;
    let link = Link {
        source: LinkSource::Part(book),
        rel_type: (if workbook.strict() {
            strict
        } else {
            transitional
        })
        .to_owned(),
    };
    let writer = Blank {
        strict: workbook.strict(),
    };
    edit.add(name, media, Box::new(writer), Some(link))?;
    Ok(NonZeroU32::MIN)
}

/// `value`, or an error when it is an `Err`. The `Err` is never returned for
/// the callers of this module: the name is the workbook part's folder and
/// `metadata.xml`, and the media type is a constant (a unit test checks that
/// it parses). `WriteError` has no variant for "a name of the engine is not
/// valid", so the error is [`WriteError::PartExists`] naming `name`.
fn built<T, E>(value: Result<T, E>, name: &str) -> Result<T, WriteError> {
    value.map_err(|_| WriteError::PartExists {
        name: name.to_owned(),
    })
}
