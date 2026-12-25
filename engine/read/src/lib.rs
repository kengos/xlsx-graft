//! xlsx-graft read: the parts of a workbook a reader of its cells needs,
//! read from a [`Package`](xlsx_graft_package::Package) in memory that does
//! not grow with the workbook's rows: the workbook's sheets and date
//! system, the shared strings table, and what the styles make of a cell's
//! number; and on them a worksheet's rows, read one at a time.
//!
//! # A book and its rows
//!
//! [`Book::open`] opens a workbook from a `Read + Seek`: its package, then
//! the parts below, each found and read once. [`Book::sheets`] lists its
//! sheets, [`Book::sheet`] finds one by name as `sheet_name_duplicate`
//! compares them (a name two sheets have finds neither, and says so:
//! [`SheetLookup`]), and
//! [`Book::rows`] reads a worksheet's rows: a [`SheetRows`] the caller
//! pulls one [`Row`] at a time from, into a buffer it hands back each time.
//! A host chooses the sheet with [`Book::choose`] ([`SheetChoice`]) and
//! opens it with [`Book::open_rows`], each saying why not as a
//! [`Refusal`], so every host refuses alike.
//!
//! What a worksheet is read to and refused for is [`SheetRows`]'s to
//! say. Beside its rows it gives the `ref` of its `dimension` and the
//! merged ranges of its `mergeCells`, read without checking either, so a
//! wrong one never stops the rows; more merged ranges than `maxMergedCells`
//! only cut the list kept, and [`SheetRows::push_merge_limit`] reports it.
//! Reading stops at the first problem, with its one diagnostic: the rows
//! before it have come, and none comes after. One event of the XML is held
//! at a time, under `maxXmlEventBytes`, and one row, under `maxRowBytes`, so
//! what a reader holds does not grow with the sheet's rows.
//!
//! # Finding a part
//!
//! [`Workbook::find`] takes the package's internal `officeDocument`
//! relationship to the workbook part, and [`Workbook::related`] the
//! workbook's internal relationship of a part type, such as the shared
//! strings table's: by relationship, never by a part name. Both the
//! Transitional and the Strict relationship types are taken
//! (ECMA-376-4:2016 and ECMA-376-1:2016 §12.3). Two of them that target
//! different parts are `relationship_type_duplicate`, since readers would
//! differ on which to take, and neither is read; two that target the same
//! part are one. An external relationship targets no part, so it is not
//! one: readers that read parts pass it over. What is found is a
//! [`Presence`](xlsx_graft_package::Presence):
//!
//! - none, where the relationships are all known, is
//!   [`Absent`](xlsx_graft_package::Presence::Absent);
//! - none where one was left out for a reason already reported, or a
//!   duplicate refused, is [`Unknown`](xlsx_graft_package::Presence::Unknown),
//!   as the package model has it;
//! - one found where others were left out is taken: most are left out for a
//!   target that is not there, which no reader takes, and holding every part
//!   to the rest would leave it unknown for a dangling link anywhere in the
//!   workbook's relationships.
//!
//! A caller finds the workbook once and looks each part type up once, so
//! each duplicate is reported once.
//!
//! # The workbook part
//!
//! [`WorkbookPart::read`] reads the workbook part (§18.2) in memory, under
//! `maxXmlBytes` (`xml_too_large`), as the styles are read: its sheets
//! (`sheets/sheet`), in order, and its [`DateSystem`]. Every other child of
//! `workbook` (`bookViews`, `definedNames`, `calcPr`, `extLst` and the
//! rest) is skipped unread.
//!
//! The defined names (`definedNames`, §18.2.6) are read only when asked for,
//! by [`Book::defined_names`], which reads the part a second time and passes
//! each [`DefinedName`] to its caller, keeping none.
//!
//! - A [`Sheet`] has its `name`, its `_xHHHH_` escapes undone, its
//!   `sheetId` and its `state`. Its part is the one the workbook's
//!   relationship its `r:id` names targets, never one found by name, and
//!   its [`SheetKind`] is that relationship's type: a worksheet, a
//!   chartsheet or a dialogsheet (Transitional or Strict, whatever the
//!   workbook's kind, §12.3), or a macro sheet ([MS-OFFMACRO2] 2.2.1.1 and
//!   2.2.1.2).
//! - Neither the `sheetId` being unique (§18.2.19) nor a name Excel would
//!   not take (past 31 characters, or with a character its formulas do not
//!   allow in a sheet name, MS-OI29500 on §18.2.19, note a) is checked: nothing here reads a
//!   sheet by its `sheetId` or writes its name.
//! - The date system is 1904 when `workbookPr@date1904` says so; else it
//!   is 1900 as the standard has it (§18.17.4.1) when `workbook@conformance`
//!   is `strict`, and 1900 with the day that never was, 1900-02-29,
//!   otherwise: Excel decides it so and ignores `dateCompatibility`
//!   (MS-OI29500 on §18.2.28, note j), which is not read.
//!
//! What a sheet is reported for, each its own diagnostic; the sheet stays
//! listed:
//!
//! - its name is another sheet's before it, letter case aside, compared as
//!   Unicode lowercases them in any locale (`sheet_name_duplicate`), which
//!   Excel requires (MS-OI29500 on §18.2.19, note d);
//! - its part is another sheet's before it (`sheet_part_duplicate`);
//! - its `r:id` names no relationship to a part, or an external one
//!   (`sheet_relationship_missing`), or one whose type is not a sheet's
//!   (`sheet_relationship_type_invalid`);
//!   it has no part then. A relationship the package model left out, for a
//!   reason already reported, is not reported again.
//!
//! What the part is refused for, each its one diagnostic, leaves it unread:
//!
//! - **Schema** (`xml_schema_invalid`): as for the styles, against
//!   CT_Workbook, CT_WorkbookPr, CT_Sheets and CT_Sheet (Strict `sml.xsd`,
//!   and the Transitional twin, whose `workbookPr` may also have
//!   `dateCompatibility`, taken in either kind); a `workbook` without
//!   `sheets`, a `sheets`
//!   without a `sheet`, a `sheet` without its `name`, `sheetId` or `r:id`;
//!   a `sheetId` that is not an `unsignedInt`, a `state`, `conformance` or
//!   `date1904` its type does not allow. An `r:id` is in the relationships
//!   namespace of the root's kind, Transitional or Strict. The values of
//!   the other attributes are not checked. Markup compatibility is taken as
//!   for the styles, and a `mc:AlternateContent` right inside `workbook`,
//!   which Excel writes there, is skipped unread.
//! - **XML**: whatever the XML reader refuses.
//!
//! # The shared strings table
//!
//! [`SharedStrings::read`] reads the table (§18.4) as a stream, one `si` at
//! a time, so neither the part nor an object per string is ever held. The
//! value of a string is its `t`, then the `t` of each rich text run `r`, as
//! written: white space is kept whatever `xml:space` says, line ends are
//! normalized as XML 1.0 §2.11 has it, and the `_xHHHH_` escapes of
//! ST_Xstring (§22.9.2.19) are undone. The phonetic runs (`rPh`) and their
//! properties (`phoneticPr`) are not part of the value; they, a run's
//! properties (`rPr`) and the extension list (`extLst`) are skipped unread.
//!
//! The strings are one run of UTF-8 bytes and a table of where each ends,
//! a `u32` each. Both stay in memory until together they would pass
//! `sharedStringsSpillBytes`; then both are moved to a
//! [`Spool`](xlsx_graft_spool::Spool) the caller's factory makes, and only
//! a write buffer of half that threshold each stays. A string is looked up
//! by its index into a caller's `String` ([`SharedStrings::get`]).
//!
//! What the table is refused for, each its one diagnostic, leaves it
//! [`SharedStrings::Unknown`]:
//!
//! - **Schema** (`xml_schema_invalid`): an element or attribute the schema
//!   (CT_Sst, CT_Rst, CT_RElt, Strict `sml.xsd` and its Transitional twin)
//!   does not allow where it stands, in another namespace than the root's
//!   (one of the two `sst` namespaces), or out of the schema's order; text
//!   where only elements may stand; a run without its `t`. What is skipped
//!   is not checked inside. An `xml:space` on the root `sst` is taken, as
//!   one on a `t` is (`sml.xsd` declares none on the root, but XML 1.0
//!   (Fifth Edition) §2.10 defines it for any element), and the values of
//!   `count`, `uniqueCount` and `xml:space`, which nothing reads, are not
//!   checked.
//!   Where only elements may stand, only white space written as such may
//!   stand between them: a character reference (`&#32;`) is text even when
//!   it stands for white space, and so is a CDATA section that holds
//!   anything, as XML 1.0 (Fifth Edition) §3 has it in the validity
//!   constraint Element Valid. An empty CDATA section holds no text.
//!   Of markup compatibility (ECMA-376-3), `mc:Ignorable` alone is taken:
//!   an element or attribute of a namespace it names is passed over, on the
//!   element that names it and inside it. Any other markup compatibility
//!   element or attribute on or in an element read is refused, as is a
//!   prefix it names that is not declared or that names markup
//!   compatibility itself; one that names SpreadsheetML or XML's own
//!   namespace is taken and changes nothing, as a namespace the reader
//!   understands is read whatever it names. What a skipped element holds
//!   is not looked at.
//! - **Limits**: more strings than `maxSharedStrings`
//!   (`shared_strings_too_many`), or more bytes of text than
//!   `maxSharedStringsBytes` (`shared_strings_too_large`), which holds the
//!   offsets to 32 bits.
//! - **XML**: whatever the XML reader refuses.
//!
//! The part's media type is not checked: the relationship says what it is.
//!
//! The part is always read to its end, and so its zip entry's CRC-32
//! checked: after a table read whole, and after a problem found on the way.
//! When the entry turns out damaged, its own diagnostic
//! (`zip_crc_mismatch`, `zip_inflate_failed`) is the only one: the problem
//! found before it was found in bytes that are not the ones written. A part
//! the zip layer refused reports nothing more.
//!
//! A `t` goes to the table as it is read, event by event, and is held to
//! the limits on the way. One event of the XML is held whole, as the XML
//! reader reads it, so one long run of text is bounded by the XML reader's
//! `maxXmlEventBytes` (`xml_event_too_large`).
//!
//! # The styles
//!
//! [`Styles::read`] reads the styles part (§18.8) in memory, under
//! `maxXmlBytes` (`xml_too_large`), as the part is small: what it keeps is
//! the [`FormatKind`] of each cell format (`cellXfs/xf`), from its
//! `numFmtId`, and nothing else. The number formats the part defines
//! (`numFmts/numFmt`) are read on the way and their format codes dropped;
//! every other child of `styleSheet` and of `xf` is skipped unread. A
//! cell's format is looked up by its index, a cell's `s`
//! ([`Styles::kind`]). With no styles part every cell is General, as Excel
//! shows it; a styles part without `cellXfs` holds no cell format, not
//! even the 0 a cell without `s` has, so each is unknown: Excel requires
//! every format a cell refers to be there (MS-OI29500 on §18.8.39, note
//! a).
//!
//! - Only the cell format counts, not the cell style (`cellStyleXfs`) it
//!   comes from, and `applyNumberFormat` is not read: in a cell format it
//!   says whether a change to the style overwrites the format, not whether
//!   the format applies (MS-OI29500 on §18.8.10, note b, and on §18.8.45,
//!   note e).
//! - An `xf` with no `numFmtId` takes 0, as the default style has: General
//!   unless the part defines 0.
//! - A `numFmtId` the part defines takes its definition, a built-in one
//!   included; two definitions of one id that make different kinds leave
//!   it [`FormatKind::Unknown`]. One it does not define takes the built-in
//!   format of §18.8.30, and is unknown when there is none (5–8, 23–26,
//!   41–44, 63–66 and past 81), which the standard leaves to the definition
//!   the workbook ought to hold.
//! - The built-in ids 27–36 and 50–58 differ by language: each takes its
//!   Japanese and Korean meaning, a date but for the times 32 and 33.
//! - A format code is read token by token, never by a pattern: its up to
//!   four sections at `;`, with what is quoted (`"..."`), escaped (`\`, and
//!   the character after `_` and `*`) and bracketed (`[Red]`, `[>100]`,
//!   `[$-411]`) passed over, but for elapsed time (`[h]`, `[mm]`, `[ss]`).
//!   `General`, or `G/` and a localized name in letters other than ASCII
//!   (`G/標準`), is General.
//!   The date and time letters left (`y`, `m`, `d`, `h`, `s`, the era `g`
//!   and `e`, the Buddhist year `b` but for the calendars `b1` and `b2`,
//!   the Japanese day of the week `a`, in
//!   either case; `e` is an exponent only as `E+` or `E-`, as in Office)
//!   decide a section's kind, an `m` being minutes right after hours or
//!   right before seconds and a month otherwise. The sections for
//!   text (one with `@`, or the fourth) do not count unless they are all
//!   there is, nor do sections of literals alone (`"-"` for zero), which
//!   show no number; sections whose kinds differ make the format unknown,
//!   but for General and Number, which make Number. `_xHHHH_` escapes in
//!   a format code are undone first.
//!
//! What the styles are refused for, each its one diagnostic, leaves them
//! [`Styles::Unknown`]:
//!
//! - **Schema** (`xml_schema_invalid`): as for the shared strings table,
//!   against CT_Stylesheet, CT_NumFmts, CT_NumFmt, CT_CellXfs and CT_Xf;
//!   and a `numFmtId` that is not an `unsignedInt`, a `numFmt` without its
//!   `numFmtId` or `formatCode`, a `cellXfs` without an `xf`. The values of
//!   the other attributes are not checked. White space between elements
//!   and markup compatibility are taken as for the shared strings table:
//!   every styles part Excel writes carries `mc:Ignorable` on
//!   `styleSheet`.
//! - **Limits**: more cell formats than `maxCellFormats`
//!   (`cell_formats_too_many`), more number formats than `maxNumberFormats`
//!   (`number_formats_too_many`).
//! - **XML**: whatever the XML reader refuses.
//!
//! The part is read whole before its XML is, so a damaged entry reports
//! its own diagnostic and nothing more.
//!
//! # Cell values
//!
//! [`Value`] is what a cell holds, typed; a string and an error value
//! borrow their text. [`Value::from_serial`] makes a cell's number the
//! [`Date`], [`Time`], [`DateTime`] or [`Elapsed`] its [`FormatKind`] says,
//! counted in the workbook's [`DateSystem`], and leaves it a number where
//! it is no date-time of Excel's: negative, not finite, past 9999-12-31,
//! or, as a date or date-time in [`DateSystem::Compatibility1900`], before
//! 1900-01-01 or on 1900-02-29. It is rounded to the millisecond.
//! [`Value::from_iso`] reads the ISO 8601 text of a `t="d"` cell, and
//! [`CellRef::parse`] a cell's `r`, to XFD1048576. Each source the rules
//! come from is in the crate docs of [`xlsx_graft_cell`] and, for a cell
//! reference, in the docs of [`CellRef::parse`]. The wall-clock types,
//! [`DateSystem`], [`CellRef`] and [`ValueError`] come from xlsx-graft-cell.
//!
//! An `Err` is a failure of the host alone ([`ReadError`]): reading the
//! package, or the spool.

mod book;
mod compat;
mod defined_names;
mod error;
mod formula_text;
mod limits;
mod range;
mod row;
mod schema;
mod shared_strings;
mod sheet_rows;
mod styles;
mod value;
mod workbook;
mod workbook_part;

pub use book::{Book, Refusal, SheetChoice, SheetLookup};
pub use defined_names::{DefinedName, NameScope};
pub use error::ReadError;
pub use formula_text::FormulaText;
pub use limits::ReadLimits;
pub use range::CellRange;
pub use row::Row;
pub use shared_strings::{Lookup, SHARED_STRINGS, SharedStrings, StringTable};
pub use sheet_rows::SheetRows;
pub use styles::{FormatKind, STYLES, Styles};
pub use value::{Date, DateTime, Elapsed, Time, Value, ValueError};
pub use workbook::Workbook;
pub use workbook_part::{DateSystem, Sheet, SheetKind, SheetPart, SheetState, WorkbookPart};
pub use xlsx_graft_cell::CellRef;

#[cfg(test)]
mod tests;
