//! The metadata part of a workbook (`xl/metadata.xml`, ECMA-376-1:2016 §18.9):
//! [`dynamic_array`] gives a package what the cell of a dynamic array's
//! formula refers to with its `cm` attribute, adding the part when the
//! workbook has none and the entries it lacks when it has one.
//!
//! - **`metadata/array.rs`**: [`DynamicArray`], the part read from a package
//!   and then written into an edit of it.
//! - **`metadata/scan.rs`**: the part read as a stream, for the numbers
//!   it already has and where the missing entries go.
//! - **`metadata/insert.rs`**: the rewriter that adds them.
//! - **`metadata/blank.rs`**: the part written for a workbook that has none.

mod array;
mod blank;
mod insert;
mod scan;
#[cfg(test)]
mod tests;

use crate::{PackageEdit, WriteError, WriteLimits};
pub use array::DynamicArray;
use std::io::{Read, Seek};
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::Diagnostics;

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
/// [`PackageEdit::finish`] runs. It is [`DynamicArray::open`] on the edit's
/// package and then [`DynamicArray::apply`]; use those two when the number
/// is needed before the edit exists.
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
    let Some(opened) = DynamicArray::open(edit.package_mut(), limits, diagnostics)? else {
        return Ok(None);
    };
    let number = opened.number();
    opened.apply(edit)?;
    Ok(Some(number))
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
