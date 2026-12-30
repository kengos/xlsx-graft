//! [`Styles`]: a workbook's styles (ECMA-376-1:2016 §18.8), found by the
//! workbook's relationship and read in memory (`sheet.rs`) into the
//! [`FormatKind`] of each cell format: the built-in number formats
//! (`kind.rs`) and those the part defines (`format.rs`), as [`Styles`]
//! says.

mod format;
mod kind;
mod sheet;

use crate::{ReadError, ReadLimits, Workbook};
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, Location};
use xlsx_graft_package::{Package, Presence};

pub use kind::FormatKind;

/// The `styles` relationship types, Transitional and Strict, of the
/// workbook's relationship to its styles.
pub const STYLES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/styles",
];

/// A workbook's styles, as far as they are known: the kind of each cell
/// format.
///
/// [`Styles::read`] reads the styles part (§18.8) in memory, under
/// `maxXmlBytes` (`xml_too_large`), as the part is small: what it keeps is
/// the [`FormatKind`] of each cell format (`cellXfs/xf`), from its
/// `numFmtId`, and nothing else. The number formats the part defines
/// (`numFmts/numFmt`) are read on the way and their format codes dropped;
/// every other child of `styleSheet` and of `xf` is skipped unread. A
/// cell's format is looked up by its index, a cell's `s`
/// ([`Styles::kind`]). With no styles part every cell is General, as Excel
/// shows it; a styles part without `cellXfs` holds no cell format, not
/// even the 0 a cell without `s` has, so each is unknown: Excel requires
/// every format a cell refers to be there (MS-OI29500 on §18.8.39, note
/// a).
///
/// - Only the cell format counts, not the cell style (`cellStyleXfs`) it
///   comes from, and `applyNumberFormat` is not read: in a cell format it
///   says whether a change to the style overwrites the format, not whether
///   the format applies (MS-OI29500 on §18.8.10, note b, and on §18.8.45,
///   note e).
/// - An `xf` with no `numFmtId` takes 0, as the default style has: General
///   unless the part defines 0.
/// - A `numFmtId` the part defines takes its definition, a built-in one
///   included; two definitions of one id that make different kinds leave
///   it [`FormatKind::Unknown`]. One it does not define takes the built-in
///   format of §18.8.30, and is unknown when there is none (5–8, 23–26,
///   41–44, 63–66 and past 81), which the standard leaves to the definition
///   the workbook ought to hold.
/// - The built-in ids 27–36 and 50–58 differ by language: each takes its
///   Japanese and Korean meaning, a date but for the times 32 and 33.
/// - A format code is read token by token, never by a pattern: its up to
///   four sections at `;`, with what is quoted (`"..."`), escaped (`\`, and
///   the character after `_` and `*`) and bracketed (`[Red]`, `[>100]`,
///   `[$-411]`) passed over, but for elapsed time (`[h]`, `[mm]`, `[ss]`).
///   `General`, or `G/` and a localized name in letters other than ASCII
///   (`G/標準`), is General.
///   The date and time letters left (`y`, `m`, `d`, `h`, `s`, the era `g`
///   and `e`, the Buddhist year `b` but for the calendars `b1` and `b2`,
///   the Japanese day of the week `a`, in
///   either case; `e` is an exponent only as `E+` or `E-`, as in Office)
///   decide a section's kind, an `m` being minutes right after hours or
///   right before seconds and a month otherwise. The sections for
///   text (one with `@`, or the fourth) do not count unless they are all
///   there is, nor do sections of literals alone (`"-"` for zero), which
///   show no number; sections whose kinds differ make the format unknown,
///   but for General and Number, which make Number. `_xHHHH_` escapes in
///   a format code are undone first.
///
/// What the styles are refused for, each its one diagnostic, leaves them
/// [`Styles::Unknown`]:
///
/// - **Schema** (`xml_schema_invalid`): as for the shared strings table,
///   against CT_Stylesheet, CT_NumFmts, CT_NumFmt, CT_CellXfs and CT_Xf;
///   and a `numFmtId` that is not an `unsignedInt`, a `numFmt` without its
///   `numFmtId` or `formatCode`, a `cellXfs` without an `xf`. The values of
///   the other attributes are not checked. White space between elements
///   and markup compatibility are taken as for the shared strings table:
///   every styles part Excel writes carries `mc:Ignorable` on
///   `styleSheet`.
/// - **Limits**: more cell formats than `maxCellFormats`
///   (`cell_formats_too_many`), more number formats than `maxNumberFormats`
///   (`number_formats_too_many`).
/// - **XML**: whatever the XML reader refuses.
///
/// The part is read whole before its XML is, so a damaged entry reports
/// its own diagnostic and nothing more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Styles {
    /// The workbook has no styles, and that is known: every cell is
    /// General.
    Absent,
    /// Whether the workbook has styles, or what they hold, is not known,
    /// for a reason already reported.
    Unknown,
    /// The kind of each cell format (`cellXfs`), in order.
    Formats(Vec<FormatKind>),
}

impl Styles {
    /// Reads the styles of `workbook` from `package`, under `limits`,
    /// pushing each problem found.
    ///
    /// # Errors
    ///
    /// [`ReadError::Package`] when reading the package fails.
    pub fn read<R: Read + Seek>(
        package: &mut Package<R>,
        workbook: &Workbook,
        limits: &ReadLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Self, ReadError> {
        let index = match workbook.related(package, &STYLES, diagnostics) {
            Presence::Part(index) => index,
            Presence::Absent => return Ok(Self::Absent),
            Presence::Unknown => return Ok(Self::Unknown),
        };
        // Read whole, so the entry's CRC-32 is checked before a byte of the
        // XML is: a damaged entry reports itself alone.
        let Some(bytes) = package.read_xml_part(index, limits.xml.max_bytes, diagnostics)? else {
            return Ok(Self::Unknown);
        };
        let location = (package.parts().get(index))
            .map(|part| Location::default().with_part(part.name().as_str()))
            .unwrap_or_default();
        match sheet::read(&bytes, limits) {
            Ok(formats) => Ok(Self::Formats(formats)),
            Err(diagnostic) => {
                diagnostics.push(diagnostic, location);
                Ok(Self::Unknown)
            }
        }
    }

    /// The kind of the cell format at `index` (a cell's `s`): General when
    /// there are no styles, and [`FormatKind::Unknown`] when they are not
    /// known or hold no format at `index`.
    #[must_use]
    pub fn kind(&self, index: u64) -> FormatKind {
        match self {
            Self::Absent => FormatKind::General,
            Self::Unknown => FormatKind::Unknown,
            Self::Formats(formats) => usize::try_from(index)
                .ok()
                .and_then(|index| formats.get(index))
                .copied()
                .unwrap_or(FormatKind::Unknown),
        }
    }
}
