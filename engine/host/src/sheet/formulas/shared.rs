//! [`SharedFormulas`]: the first cell of each shared formula, and the formula
//! of another cell of it: the first cell's formula with its relative
//! references shifted to that cell.

use crate::formula::{FormulaOmitted, StatedFormula, is_too_long};
use std::collections::HashMap;
use xlsx_graft_formula::RelativeFormula;
use xlsx_graft_read::{CellFormula, CellRange, CellRef, FormulaKind, FormulaText};

/// The most first cells remembered.
const MAX_HEADS: usize = 65_536;
/// The most bytes of text the remembered first cells hold.
const MAX_HEAD_BYTES: usize = 4_194_304;
/// The bytes of shifted formulas after which no more is shifted. The formulas
/// returned come to 4,000,000 bytes at most ([`super::returned::MAX_FORMULA_CHARS`]
/// characters), so only formulas left out after shifting reach it.
const MAX_SHIFTED_BYTES: usize = 16_777_216;

/// The first cells of the shared formulas read so far, by `si`.
#[derive(Debug, Default)]
pub(super) struct SharedFormulas {
    heads: HashMap<u32, Head>,
    /// The bytes of text `heads` hold.
    text_bytes: usize,
    /// The bytes of the formulas shifted so far.
    shifted_bytes: usize,
}

/// The first cell of a shared formula.
#[derive(Debug)]
struct Head {
    cell: CellRef,
    /// The cells the formula is shared over, its `ref`.
    range: CellRange,
    formula: HeadFormula,
}

/// What the formula of a first cell gives the other cells.
#[derive(Debug)]
enum HeadFormula {
    Shiftable {
        formula: RelativeFormula,
        /// The bytes of text `formula` holds.
        text_bytes: usize,
    },
    /// Longer than a view returns; its text is not held.
    TooLong,
    /// Its text was not kept, or it cannot be shifted.
    Unshiftable,
}

impl HeadFormula {
    /// The bytes of text held, which count against [`MAX_HEAD_BYTES`].
    fn text_bytes(&self) -> usize {
        match self {
            Self::Shiftable { text_bytes, .. } => *text_bytes,
            Self::TooLong | Self::Unshiftable => 0,
        }
    }
}

impl SharedFormulas {
    /// Takes `formula`, an `f` that is not empty. An `f` whose `t` is shared
    /// or unknown may be a new first cell, so it forgets the first cell of its
    /// `si`, or every first cell when it has no `si` that can be read, and of
    /// these only a shared one with an `si` and a `ref` is remembered. A new
    /// first cell that cannot be read must not leave the earlier formula in
    /// use: the later cells would be given another formula than theirs.
    ///
    /// A normal, array or data table formula forgets nothing, even with an
    /// `si`: its `t` says that it is no part of a shared formula.
    pub(super) fn written(&mut self, formula: &CellFormula) {
        if !matches!(formula.kind, FormulaKind::Shared | FormulaKind::Unknown) {
            return;
        }
        match formula.shared_index {
            Some(index) => self.forget(index),
            None => self.forget_all(),
        }
        if let (FormulaKind::Shared, Some(index), Some(range)) =
            (formula.kind, formula.shared_index, formula.range)
        {
            self.keep(index, formula.cell, range, formula.text.as_ref());
        }
    }

    fn forget(&mut self, index: u32) {
        if let Some(head) = self.heads.remove(&index) {
            self.text_bytes = self.text_bytes.saturating_sub(head.formula.text_bytes());
        }
    }

    /// Forgets every first cell. The map is replaced, not cleared: a cleared
    /// map keeps its capacity, and clearing it takes time in proportion to
    /// that, which a workbook could make happen again and again.
    fn forget_all(&mut self) {
        self.heads = HashMap::new();
        self.text_bytes = 0;
    }

    /// Remembers `cell` as the first cell of the shared formula `index` over
    /// `range`, its text `text`, unless a limit is reached. No first cell of
    /// `index` is held.
    fn keep(&mut self, index: u32, cell: CellRef, range: CellRange, text: Option<&FormulaText>) {
        if self.heads.len() >= MAX_HEADS {
            return;
        }
        let formula = match text {
            None => HeadFormula::Unshiftable,
            Some(FormulaText::TooLong) => HeadFormula::TooLong,
            Some(FormulaText::Whole(text)) if is_too_long(text) => HeadFormula::TooLong,
            Some(FormulaText::Whole(text)) => {
                if self.text_bytes.saturating_add(text.len()) > MAX_HEAD_BYTES {
                    return;
                }
                match RelativeFormula::read(text.clone()) {
                    Ok(formula) => HeadFormula::Shiftable {
                        formula,
                        text_bytes: text.len(),
                    },
                    Err(_) => HeadFormula::Unshiftable,
                }
            }
        };
        self.text_bytes = self.text_bytes.saturating_add(formula.text_bytes());
        let head = Head {
            cell,
            range,
            formula,
        };
        self.heads.insert(index, head);
    }

    /// The formula of `cell`, a cell of the shared formula `index` with no
    /// text of its own. When it is left out as [`FormulaOmitted::Shared`], the
    /// first cell is given too, if one is remembered.
    pub(super) fn expanded(
        &mut self,
        cell: CellRef,
        index: Option<u32>,
    ) -> (StatedFormula, Option<CellRef>) {
        let left_out = |reason| (StatedFormula::Omitted(reason), None);
        let Some(head) = index.and_then(|index| self.heads.get(&index)) else {
            return left_out(FormulaOmitted::Shared);
        };
        let not_written = (
            StatedFormula::Omitted(FormulaOmitted::Shared),
            Some(head.cell),
        );
        if !head.range.overlaps(CellRange::new(cell, cell)) {
            return not_written;
        }
        let formula = match &head.formula {
            HeadFormula::Shiftable { formula, .. } => formula,
            HeadFormula::TooLong => return left_out(FormulaOmitted::TooLong),
            HeadFormula::Unshiftable => return not_written,
        };
        if self.shifted_bytes >= MAX_SHIFTED_BYTES {
            return left_out(FormulaOmitted::Limit);
        }
        let columns = i64::from(cell.column()).saturating_sub(i64::from(head.cell.column()));
        let rows = i64::from(cell.row()).saturating_sub(i64::from(head.cell.row()));
        let Ok(text) = formula.shifted(columns, rows) else {
            return not_written;
        };
        self.shifted_bytes = self.shifted_bytes.saturating_add(text.len());
        (StatedFormula::of(FormulaText::Whole(text)), None)
    }
}
