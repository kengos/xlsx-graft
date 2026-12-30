//! [`ReadLimits`]: how much of a workbook's parts the reader admits, and
//! when it moves them out of memory.

use xlsx_graft_diagnostics::Limit;
use xlsx_graft_xml::XmlLimits;

/// The limits the parts of a workbook are read under.
///
/// The defaults are provisional, to be revisited against large real
/// workbooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// The limits on each XML part read. The shared strings table is read
    /// as a stream, so `max_bytes` does not apply to it; the styles are
    /// read in memory, so it does.
    pub xml: XmlLimits,
    /// The most strings the shared strings table may hold. Policy name
    /// `maxSharedStrings`.
    pub max_shared_strings: Limit,
    /// The most bytes of text, as UTF-8, the shared strings table may hold
    /// in all. The offsets into the text are 32-bit, so a value past
    /// `u32::MAX` is held to it. Policy name `maxSharedStringsBytes`.
    pub max_shared_strings_bytes: Limit,
    /// The bytes of text and offsets the shared strings table holds in
    /// memory before it moves both to a spool. Once moved, each keeps a
    /// write buffer of half this in memory. Policy name
    /// `sharedStringsSpillBytes`.
    pub shared_strings_spill_bytes: u64,
    /// The most cell formats (`xf` in `cellXfs`) the styles may hold.
    /// Policy name `maxCellFormats`.
    pub max_cell_formats: Limit,
    /// The most number formats (`numFmt` in `numFmts`) the styles may hold.
    /// Policy name `maxNumberFormats`.
    pub max_number_formats: Limit,
    /// The most merged ranges (`mergeCell` in `mergeCells`) of one sheet
    /// whose `ref` is kept; one past it is counted, and
    /// [`SheetRows::push_merge_limit`](crate::SheetRows::push_merge_limit)
    /// reports it as `merged_cells_too_many`. Policy name `maxMergedCells`.
    pub max_merged_cells: Limit,
    /// The most bytes of text, as UTF-8, one row of a sheet may hold: its
    /// strings and error values together, and the text of the value being
    /// read, a number's included. One XML event is held to
    /// `maxXmlEventBytes`, but a value may run over many. When
    /// [`SheetRows::with_formulas`](crate::SheetRows::with_formulas) asks
    /// for a row's formulas, their texts are held apart from the values, to
    /// as many bytes again; a formula past them is too long, not
    /// `row_too_large`. Policy name `maxRowBytes`.
    pub max_row_bytes: Limit,
}

impl ReadLimits {
    /// The default `max_shared_strings`: an offset table of 64 MiB.
    pub const DEFAULT_MAX_SHARED_STRINGS: u64 = 16 * 1024 * 1024;
    /// The default `max_shared_strings_bytes`: as far as 32-bit offsets
    /// reach, which a part within the default `maxEntryBytes` of 2 GiB does
    /// not pass.
    pub const DEFAULT_MAX_SHARED_STRINGS_BYTES: u64 = u32::MAX as u64;
    /// The default `shared_strings_spill_bytes`, 32 MiB.
    pub const DEFAULT_SHARED_STRINGS_SPILL_BYTES: u64 = 32 * 1024 * 1024;
    /// The default `max_cell_formats`: past the 65,430 Excel writes at
    /// most (MS-OI29500 on §18.8.10, note a).
    pub const DEFAULT_MAX_CELL_FORMATS: u64 = 65_536;
    /// The default `max_number_formats`: as many as there are `numFmtId`
    /// values Excel admits (MS-OI29500 on §18.18.47, note a).
    pub const DEFAULT_MAX_NUMBER_FORMATS: u64 = 65_536;
    /// The default `max_merged_cells`, 262,144: each range kept is 16 bytes
    /// (two cell references of 8 bytes), 4 MiB at the most, and up to 8 MiB
    /// while the list of ranges grows.
    pub const DEFAULT_MAX_MERGED_CELLS: u64 = 262_144;
    /// The default `max_row_bytes`, 64 MiB.
    pub const DEFAULT_MAX_ROW_BYTES: u64 = 64 * 1024 * 1024;
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            xml: XmlLimits::default(),
            max_shared_strings: Limit::default_of(Self::DEFAULT_MAX_SHARED_STRINGS),
            max_shared_strings_bytes: Limit::default_of(Self::DEFAULT_MAX_SHARED_STRINGS_BYTES),
            shared_strings_spill_bytes: Self::DEFAULT_SHARED_STRINGS_SPILL_BYTES,
            max_cell_formats: Limit::default_of(Self::DEFAULT_MAX_CELL_FORMATS),
            max_number_formats: Limit::default_of(Self::DEFAULT_MAX_NUMBER_FORMATS),
            max_merged_cells: Limit::default_of(Self::DEFAULT_MAX_MERGED_CELLS),
            max_row_bytes: Limit::default_of(Self::DEFAULT_MAX_ROW_BYTES),
        }
    }
}
