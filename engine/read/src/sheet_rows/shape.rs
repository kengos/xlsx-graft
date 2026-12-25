//! The schema shape of a worksheet part: the elements read ([`Frame`]) and
//! where each may stand ([`child`]), and the attributes each may have
//! ([`attributes`](attributes()), `shape/attributes.rs`), read into what the
//! walk needs of them ([`Values`]).
//! A cell's inline string is a rich text string, whose shape is
//! `shared_strings/rst.rs`'s.
//!
//! Each frame knows how far into its schema sequence it is (its stage), so
//! a child is admitted only in the schema's order and as often as it may
//! come, as in the other parts.

mod attributes;

pub(super) use attributes::{Kind, Values, attributes, reference};

use crate::shared_strings::rst;

/// The children of `worksheet` (CT_Worksheet), in their order.
const WORKSHEET: [&str; 38] = [
    "sheetPr",
    "dimension",
    "sheetViews",
    "sheetFormatPr",
    "cols",
    "sheetData",
    "sheetCalcPr",
    "sheetProtection",
    "protectedRanges",
    "scenarios",
    "autoFilter",
    "sortState",
    "dataConsolidate",
    "customSheetViews",
    "mergeCells",
    "phoneticPr",
    "conditionalFormatting",
    "dataValidations",
    "hyperlinks",
    "printOptions",
    "pageMargins",
    "pageSetup",
    "headerFooter",
    "rowBreaks",
    "colBreaks",
    "customProperties",
    "cellWatches",
    "ignoredErrors",
    "smartTags",
    "drawing",
    "legacyDrawing",
    "legacyDrawingHF",
    "drawingHF",
    "picture",
    "oleObjects",
    "controls",
    "webPublishItems",
    "tableParts",
];

/// An element being read, and its stage in its schema sequence.
#[derive(Debug, Clone, Copy)]
pub(super) enum Frame {
    /// `worksheet` (CT_Worksheet): the children of [`WORKSHEET`], then
    /// `extLst?`, `sheetData` the only one required; `offset` is where it
    /// starts, and `data` whether `sheetData` was read.
    Worksheet { stage: u8, offset: u64, data: bool },
    /// `sheetData` (CT_SheetData): `row*`.
    SheetData,
    /// `row` (CT_Row): `c*`, then `extLst?`.
    Row { stage: u8 },
    /// `c` (CT_Cell): `f?`, `v?`, `is?`, then `extLst?`; `inline` when its
    /// value is its `is`, else its `v`.
    Cell { stage: u8, inline: bool },
    /// `v` (ST_Xstring), whose text is the cell's value.
    Value,
    /// `is`, or an element in it.
    Rst(rst::Frame),
}

/// What a child element is to its parent.
pub(super) enum Child {
    /// An element to read.
    Read(Frame),
    /// An element to skip, with all it holds.
    Skip,
    /// `dimension`, skipped but for its `ref`.
    Dimension,
    /// `mergeCells`, skipped but for the `ref` of its `mergeCell` children.
    Merges,
    /// `f`, skipped but for the cell's formula, when it is asked for.
    Formula,
}

/// What the element `local` at `offset` is as a child of `parent`, moving
/// `parent` on to its stage; `None` when it may not stand there.
pub(super) fn child(parent: &mut Frame, local: &str, offset: u64) -> Option<Child> {
    let (at, stage, repeats, child) = match (parent, local) {
        (Frame::Rst(frame), _) => {
            return rst::child(frame, local, offset).map(|child| match child {
                rst::Child::Read(frame) => Child::Read(Frame::Rst(frame)),
                rst::Child::Skip => Child::Skip,
            });
        }
        (Frame::Worksheet { stage: at, .. }, "extLst") => (at, 39, false, Child::Skip),
        (
            Frame::Worksheet {
                stage: at, data, ..
            },
            _,
        ) => {
            let stage = WORKSHEET.iter().position(|&name| name == local)?;
            let child = match local {
                "sheetData" => {
                    *data = true;
                    Child::Read(Frame::SheetData)
                }
                "dimension" => Child::Dimension,
                "mergeCells" => Child::Merges,
                _ => Child::Skip,
            };
            let repeats = matches!(local, "cols" | "conditionalFormatting");
            (at, u8::try_from(stage + 1).ok()?, repeats, child)
        }
        (Frame::SheetData, "row") => return Some(Child::Read(Frame::Row { stage: 0 })),
        (Frame::Row { stage: at }, "c") => {
            let cell = Frame::Cell {
                stage: 0,
                inline: false,
            };
            (at, 1, true, Child::Read(cell))
        }
        (Frame::Row { stage: at }, "extLst") => (at, 2, false, Child::Skip),
        (Frame::Cell { stage: at, inline }, _) => {
            let (stage, child) = match local {
                "f" => (1, Child::Formula),
                "v" if !*inline => (2, Child::Read(Frame::Value)),
                "v" => (2, Child::Skip),
                "is" if *inline => (3, Child::Read(Frame::Rst(rst::Frame::Rst { stage: 0 }))),
                "is" => (3, Child::Skip),
                "extLst" => (4, Child::Skip),
                _ => return None,
            };
            (at, stage, false, child)
        }
        _ => return None,
    };
    let admitted = stage > *at || (stage == *at && repeats);
    *at = stage;
    admitted.then_some(child)
}
