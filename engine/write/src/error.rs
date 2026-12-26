//! [`WriteError`]: the failures that writing a zip or editing a package can
//! end in.

mod from;

use crate::sheet::{CellRange, SheetError};
use std::fmt;
use std::io;
use thiserror::Error;
use xlsx_graft_cell::{CellError, CellRef};
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_package::PartName;
use xlsx_graft_spool::SpoolError;

/// The kind of a formula that owns the value of the cells in its `ref`
/// (`f@t`, ECMA-376-1:2016 §18.3.1.40). A kind can be added later, so a
/// `match` needs a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormulaRange {
    /// A shared formula (`t="shared"`): the cell that has its `ref`.
    Shared,
    /// An array formula (`t="array"`): its `ref`.
    Array,
    /// A data table (`t="dataTable"`): its `ref`.
    DataTable,
}

impl fmt::Display for FormulaRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Shared => "shared",
            Self::Array => "array",
            Self::DataTable => "data table",
        })
    }
}

/// A failure of the host, a name that no zip can hold, a call that cannot be
/// carried out on the package it is made on, or the content a rewriter
/// refuses: never a problem in the workbook itself, which is a diagnostic.
#[derive(Debug, Error)]
pub enum WriteError {
    /// Writing the zip, or reading the archive an entry is copied from,
    /// failed.
    #[error("writing the zip failed: {0}")]
    Io(#[source] io::Error),
    /// The scratch storage the deflated content is held in failed.
    #[error("the scratch storage of the zip failed: {0}")]
    Spool(#[from] SpoolError),
    /// An earlier call failed or left a partial entry, so this call writes
    /// nothing. For a `ZipWriter` or a `PackageEdit`, what was written is not
    /// a zip. For a [`RowsWriter`](crate::RowsWriter), the rows stored are
    /// incomplete.
    #[error("an earlier call failed or left a partial entry: the output is not whole")]
    Unusable,
    /// An entry name is longer than the 65,535 bytes a zip name field holds
    /// (APPNOTE 6.3.10 §4.4.10).
    #[error("an entry name of {length} bytes is longer than a zip holds")]
    EntryNameTooLong {
        /// The length of the name in bytes.
        length: usize,
    },
    /// A part the call names is not in the package: the part to replace or
    /// remove, or the source of a link. The caller made a mistake.
    #[error("the package has no part {name}")]
    PartMissing {
        /// The part name as the caller gave it.
        name: String,
    },
    /// A name the call would take is not free. It is the name of the part to
    /// add, the name of the Relationships part a link would make, or the name
    /// of the Relationships part that a part added would have as its own and
    /// that the package holds already. It overlaps a name of the package the
    /// edit writes: a part of the package (the name of a part removed
    /// included), a name the package refused an entry for (a duplicate, or
    /// derived from another name, or no part name), a part added, or a
    /// Relationships part to be made. It overlaps when it is the same part,
    /// ASCII letter case aside, or one is the other and `/` and one or more
    /// segments (ECMA-376-2:2021 §6.2.2.3). The caller made a mistake.
    #[error(
        "the name {name} is the same part as a name of the package, or a folder of one, or in a folder of one"
    )]
    PartExists {
        /// The name refused. For a Relationships part a link would make, it
        /// is built from the spelling the package has of the link's source;
        /// for the Relationships part of the part added, from the spelling the
        /// caller gave the part; for the part itself, as the caller gave it.
        name: String,
    },
    /// The call names a Relationships part, which is written by the edit
    /// from the links of the parts it adds and the parts it removes, never
    /// replaced, removed or added by the caller.
    #[error("{name} is a Relationships part, which the edit writes itself")]
    PartReserved {
        /// The part name as the caller gave it.
        name: String,
    },
    /// A link names a source whose relationships are not all known: its
    /// Relationships part could not be read whole, so a new relationship
    /// might take an `Id` it already uses. For the package itself, `name`
    /// is `/_rels/.rels`; otherwise the name of the source part.
    #[error("the relationships of {name} are not all known, so one cannot be added to them")]
    RelationshipsUnknown {
        /// The source of the link: the part's name, or `/_rels/.rels`.
        name: String,
    },
    /// A part cannot be removed because the package's Relationships parts
    /// were not all read whole, so the relationships that target the part
    /// are not all known and some might be left pointing at nothing.
    #[error("the relationships of the package are not all known, so a part cannot be removed")]
    GraphIncomplete,
    /// The `rel_type` of a link has a character XML 1.0 does not allow (a
    /// control character such as U+0001, or U+FFFE or U+FFFF), which would
    /// make the Relationships part not well-formed. Nothing was changed. The
    /// caller made a mistake.
    #[error("the relationship type {rel_type:?} has a character XML does not allow")]
    RelationshipTypeInvalid {
        /// The type as the caller gave it.
        rel_type: String,
    },
    /// [`RowsWriter::push`](crate::RowsWriter::push) was given a row number
    /// that is not after the number of the last row pushed (a row without
    /// cells included). Nothing was written, and the writer is as it was
    /// before the call. The caller made a mistake.
    #[error("row {row} is not after row {last}, the last row pushed")]
    RowOutOfOrder {
        /// The row number given.
        row: u32,
        /// The number of the last row pushed.
        last: u32,
    },
    /// [`RowsWriter::push`](crate::RowsWriter::push) was given a row number
    /// that is 0 or past 1,048,576, the last row of a sheet. Nothing was
    /// written, and the writer is as it was before the call. The caller made
    /// a mistake.
    #[error("row {row} is outside the sheet (1 to 1048576)")]
    RowOutOfRange {
        /// The row number given.
        row: u32,
    },
    /// [`RowsWriter::push`](crate::RowsWriter::push) was given a row whose
    /// height is not finite, is below 0 or is above 409 points, the greatest
    /// row height Excel accepts (Excel specifications and limits). Nothing
    /// was written, and the writer is as it was before the call. The caller
    /// made a mistake.
    #[error("the height {height} of row {row} is not a number from 0 to 409")]
    RowHeightOutOfRange {
        /// The row number given.
        row: u32,
        /// The height as the caller gave it.
        height: f64,
    },
    /// A cell given to [`RowsWriter::push`](crate::RowsWriter::push) is in
    /// column 0 or past 16,384 (XFD), the last column of a sheet. Nothing was
    /// written, and the writer is as it was before the call. The caller made
    /// a mistake.
    #[error("column {column} of row {row} is outside the sheet (1 to 16384)")]
    ColumnOutOfRange {
        /// The number of the row being pushed.
        row: u32,
        /// The column given.
        column: u16,
    },
    /// A cell given to [`RowsWriter::push`](crate::RowsWriter::push) is in a
    /// column that is not after the column of the cell before it in the row.
    /// Nothing was written, and the writer is as it was before the call. The
    /// caller made a mistake.
    #[error(
        "column {column} of row {row} is not after column {last}, the column of the cell before it"
    )]
    CellOutOfOrder {
        /// The number of the row being pushed.
        row: u32,
        /// The column given.
        column: u16,
        /// The column of the cell before it.
        last: u16,
    },
    /// [`RowsWriter::push_cell`](crate::RowsWriter::push_cell) was called
    /// while no row is open: before the first
    /// [`open_row`](crate::RowsWriter::open_row), or after the row was closed
    /// by [`close_row`](crate::RowsWriter::close_row), a
    /// [`push`](crate::RowsWriter::push) or another `open_row`. Nothing was
    /// written, and the writer is as it was before the call. The caller made
    /// a mistake.
    #[error("a cell was given with no row open")]
    NoOpenRow,
    /// `write_cell` refused the value of a cell given to
    /// [`RowsWriter::push`](crate::RowsWriter::push): a number that is not
    /// finite, an integer whose absolute value is past 2^53, a date that has
    /// no serial date-time in the date system, or an array formula whose last
    /// cell is above or to the left of its cell. Nothing was written, and the
    /// writer is as it was before the call. The caller made a mistake.
    #[error("the cell {at} is refused: {source}")]
    CellRefused {
        /// The cell whose value was refused.
        at: CellRef,
        /// Why the value was refused.
        #[source]
        source: CellError,
    },
    /// The built-in blank workbook ([`blank::package`](crate::blank::package))
    /// could not be opened as a package: a mistake of the engine, not of the
    /// caller.
    #[error("the built-in blank workbook could not be opened")]
    BlankUnreadable,
    /// [`SheetEdit::apply`](crate::sheet::SheetEdit::apply) was given a value
    /// for a cell that a formula of the part owns: the cell of a shared
    /// formula that has the `ref` (the cell that holds the formula's text), a
    /// cell of an array formula's `ref` other than its top-left cell, or a
    /// cell of a data table's `ref`. The cell's value is the formula's result,
    /// so writing it would break the formula. A new format for such a cell
    /// (`set_cell_style`) is not refused. The caller made a mistake: the
    /// workbook is not damaged, so this is not a diagnostic.
    #[error(
        "the cell {cell} of {part} is in the {formula} formula of {range}, which owns its value"
    )]
    CellInFormula {
        /// The worksheet part of the [`SheetEdit`](crate::sheet::SheetEdit)
        /// whose rewriter found the cell, so that a caller that applied the
        /// edits of several worksheets knows which one it was.
        part: PartName,
        /// The cell that was given a value.
        cell: CellRef,
        /// The `ref` of the formula.
        range: CellRange,
        /// The kind of the formula.
        formula: FormulaRange,
    },
    /// The package has a core properties relationship whose target is
    /// outside the package (`TargetMode="External"`) and none whose target
    /// is a part inside it, so `set_core_dates` has no part to write the
    /// dates to. A package has at most one core properties relationship
    /// (ECMA-376-2:2021 §8.2), so the call does not add a second one beside
    /// it.
    #[error("the package's core properties relationship targets {target}, outside the package")]
    CorePropertiesExternal {
        /// The `Target` of the relationship, as the package has it.
        target: String,
    },
    /// [`metadata::dynamic_array`](crate::metadata::dynamic_array) cannot read
    /// the workbook's metadata part: the workbook's `sheetMetadata`
    /// relationships all target outside the package (`name` is the `Target`
    /// of the first), or the part the first one targets (`name`) has a zip
    /// entry that cannot be read, XML that is not well formed or over the
    /// limits, a root that is not `metadata` of the main namespace, or the
    /// number of the type, of the future metadata's `bk` or of the cell's `bk`
    /// would pass 2147483647. Nothing is written over it.
    #[error(
        "the metadata part {name} cannot be read, so a dynamic array's metadata cannot be added to it"
    )]
    MetadataUnreadable {
        /// The part's name, or the `Target` of the external relationship.
        name: String,
    },
    /// A data validation that a sheet cannot take beside the ones it has:
    /// [`SheetEdit::add_data_validation`](crate::sheet::SheetEdit::add_data_validation)
    /// or
    /// [`DataValidationsWriter::push`](crate::sheet::DataValidationsWriter::push)
    /// refused it. Nothing was changed. The caller made a mistake, except for
    /// a [`SheetError::RuleRangesTooMany`] of a part whose own list already
    /// has more ranges than are held.
    #[error(transparent)]
    Sheet(#[from] SheetError),
    /// [`DataValidationsWriter::push`](crate::sheet::DataValidationsWriter::push)
    /// or [`SheetEdit::add_data_validation`](crate::sheet::SheetEdit::add_data_validation)
    /// was given more rules for `dataValidations`, or for the x14 extension,
    /// than a sheet holds ([MS-OI29500] §2.1.614, [MS-XLSX] §2.6.3). Nothing
    /// was written, and the writer or the edit is as it was before the call.
    /// The caller made a mistake.
    #[error(
        "a sheet holds at most {limit} data validations in `dataValidations`, and as many in the x14 extension"
    )]
    TooManyDataValidations {
        /// The most.
        limit: usize,
    },
    /// A formula of a data validation has more UTF-16 code units than a
    /// formula may have, once the renames and deletes made after the rule was
    /// added are written into it. `PackageEdit::finish` fails. The caller
    /// made a mistake.
    #[error(
        "a formula of the rule added at line {line} is more than {limit} UTF-16 code units once the sheets are renamed or deleted"
    )]
    RuleFormulaTooLong {
        /// The `line` given to
        /// [`DataValidation::added_after`](crate::sheet::DataValidation::added_after).
        line: u64,
        /// The most UTF-16 code units a formula has.
        limit: usize,
    },
    /// A rewriter or writer refused the content of a part. The diagnostic
    /// says why, and `PackageEdit::finish` pushes it at the part and returns
    /// `Ok(None)`.
    #[error("the content of a part is refused ({}): {}", .0.code(), .0.message())]
    Invalid(Diagnostic),
}
