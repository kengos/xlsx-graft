//! [`ColumnSpans`]: how wide each column of a sheet is shown, as runs of
//! columns, for what is placed on the sheet by pixels.

use super::NewWorksheet;
use super::columns::ColumnWidth;
use xlsx_graft_cell::CellRef;

/// The last column, XFD.
const LAST: u16 = CellRef::MAX_COLUMN;

/// The pixels of a column that nothing gives a width: those of Excel for the
/// font Calibri 11.
const DEFAULT: u32 = 64;

/// The columns `first` to `last` (1 is A), each `pixels` wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ColumnSpan {
    pub(crate) first: u16,
    pub(crate) last: u16,
    pub(crate) pixels: u32,
}

/// The first and the last of a run of columns and how many pixels each is wide,
/// `None` for as many as a column that nothing gives a width.
pub(in crate::sheet) type Run = (u16, u16, Option<u32>);

/// How wide every column of a sheet is, in pixels: what a note is placed by. That a
/// column has no width is exact. The other widths are an estimate, for a font whose
/// widest digit is 7 pixels, as Calibri 11 has at 100%: the font of the workbook is
/// not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnSpans {
    /// Runs of columns that follow one another from A to XFD.
    spans: Vec<ColumnSpan>,
}

/// The pixels of a column `width` characters wide, for a font whose widest digit
/// is 7 pixels (Calibri 11; ECMA-376-1:2016 §18.3.1.13); `None` for a width that
/// Excel does not take, one that is not 0 to 255. The 0 of a width of 0 is exact,
/// and the others are an estimate: the widest digit of another font is not 7 pixels.
pub(in crate::sheet) fn pixels(width: f64) -> Option<u32> {
    let pixels = || ((256.0 * width + 18.0) / 256.0 * 7.0) as u32;
    (0.0..=255.0).contains(&width).then(pixels)
}

/// The pixels of a column of a sheet whose `baseColWidth` is `characters`, for the
/// same font: Excel adds 5 pixels and rounds up to a multiple of 8.
pub(in crate::sheet) fn base_pixels(characters: u8) -> u32 {
    (u32::from(characters) * 7 + 5).next_multiple_of(8)
}

impl ColumnSpans {
    /// The columns `runs`, in ascending order without overlap, and between them
    /// those that nothing gives a width, `default` pixels wide, or as Excel has
    /// them when that is `None`.
    pub(in crate::sheet) fn new(runs: impl IntoIterator<Item = Run>, default: Option<u32>) -> Self {
        let default = default.unwrap_or(DEFAULT);
        let mut spans = Vec::new();
        let mut next = 1;
        for (first, last, pixels) in runs.into_iter().chain([(LAST + 1, LAST + 1, None)]) {
            if next < first {
                spans.push(ColumnSpan {
                    first: next,
                    last: first - 1,
                    pixels: default,
                });
            }
            if first <= LAST {
                let pixels = pixels.unwrap_or(default);
                spans.push(ColumnSpan {
                    first,
                    last,
                    pixels,
                });
            }
            next = last + 1;
        }
        Self { spans }
    }

    /// The runs, from A to XFD.
    pub(crate) fn iter(&self) -> impl Iterator<Item = ColumnSpan> {
        self.spans.iter().copied()
    }
}

impl NewWorksheet {
    /// How wide each column of the sheet is, as its [`columns`](Self::columns)
    /// say.
    #[must_use]
    pub fn column_spans(&self) -> ColumnSpans {
        let widths = self.columns.iter().flat_map(|columns| columns.widths());
        let run = |width: &ColumnWidth| (width.first(), width.last(), pixels(width.width()));
        ColumnSpans::new(widths.map(run), None)
    }
}
