//! [`FormulaKind`] and [`FormulaResult`]: how a formula cell's formula is
//! written and the value it was last calculated to.

use crate::{CellRef, ErrorValue};
use std::num::NonZeroU32;

/// How the `<f>` of a formula cell is written (ECMA-376-1:2016 §18.3.1.40).
///
/// An array formula covers the cells from the one it is written in to
/// `last`, so the cell is its top-left corner: a `last` whose row or column
/// is above or to the left of the cell's is refused with
/// [`CellError::ArrayRange`](crate::CellError::ArrayRange).
///
/// The cells of the range other than the top-left one are written by the
/// caller. Whether the range overlaps another array formula, a merged range
/// or a table is not checked, and Excel asks to repair a workbook where it
/// does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormulaKind {
    /// A formula of the cell alone: `<f>…</f>`.
    Normal,
    /// An array formula entered with Ctrl+Shift+Enter, over the cells from
    /// the one written to `last`: `<f t="array" ref="A1:C3">…</f>`. When
    /// `last` is the cell itself, `ref` is the cell (`A1`).
    Array {
        /// The bottom-right cell of the range the formula covers.
        last: CellRef,
    },
    /// A dynamic array formula (one that may spill): an array formula as
    /// [`Array`](Self::Array) writes it, in a cell that also has `cm`, the
    /// number of the `cellMetadata` entry of the workbook's `metadata.xml`
    /// that marks it dynamic.
    ///
    /// The `cm` is counted from 1. MS-OI29500 on ECMA-376-1:2016 §18.3.1.4,
    /// note a, says that ECMA-376-1:2016 counts `@cm` from 0 and that Office
    /// reads the `cellMetadata` as counted from 1; this follows Office, so
    /// `cm="0"` is never written.
    DynamicArray {
        /// The bottom-right cell of the range the formula covers: the cell
        /// itself for a formula that has not spilled, or the last cell of the
        /// spill range.
        last: CellRef,
        /// The `cm` of the cell: 2147483647 or less (MS-OI29500 on
        /// ECMA-376-1:2016 §18.3.1.4, note d: Office requires `cm` below
        /// 2147483648). Pass the number `metadata::dynamic_array` of
        /// xlsx-graft-write returns. This crate does not check the upper
        /// limit.
        metadata: NonZeroU32,
    },
}

/// The value a formula was last calculated to, written as the cell's `<v>`
/// with the `t` that says its type: a number has none, a string is `str`, a
/// boolean `b` and an error value `e`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum FormulaResult<'a> {
    /// A number; NaN and the infinities are refused with
    /// [`CellError::NotFinite`](crate::CellError::NotFinite).
    Number(f64),
    /// Text (`t="str"`), cut at 32,767 UTF-16 code units like a string
    /// cell's.
    String(&'a str),
    /// A boolean (`t="b"`).
    Bool(bool),
    /// An error value (`t="e"`).
    Error(ErrorValue),
}
