//! [`Sqref`]: the cell ranges an element applies to, as its `sqref` writes
//! them (ST_Sqref, ECMA-376-1:2016 §18.18.76).

use super::{CellRange, SheetError};
use std::fmt;

/// One or more cell ranges, as an `sqref` attribute or `xm:sqref` element
/// holds them.
///
/// [`fmt::Display`] writes the ranges in the order given with a space between
/// two, a range of one cell as that cell (`A1`) and any other as its two
/// corners (`A1:B2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sqref {
    ranges: Vec<CellRange>,
}

impl Sqref {
    /// The most ranges. [MS-OI29500] §2.1.1092 gives 8,192 for an ST_Sqref
    /// whose use states no other, less than the 32,767 it gives for
    /// `dataValidation` (§2.1.613): the lower one is taken, so that a `Sqref`
    /// can be used by any element.
    const LIMIT: usize = 8_192;

    /// The ranges, as given: ranges may share cells.
    ///
    /// # Errors
    ///
    /// [`SheetError::SqrefEmpty`] for no range, [`SheetError::SqrefTooMany`]
    /// for more than 8,192.
    pub fn new(ranges: Vec<CellRange>) -> Result<Self, SheetError> {
        if ranges.is_empty() {
            return Err(SheetError::SqrefEmpty);
        }
        if ranges.len() > Self::LIMIT {
            return Err(SheetError::SqrefTooMany {
                count: ranges.len(),
                limit: Self::LIMIT,
            });
        }
        Ok(Self { ranges })
    }

    /// The ranges, in the order given.
    #[must_use]
    pub fn ranges(&self) -> &[CellRange] {
        &self.ranges
    }
}

impl From<CellRange> for Sqref {
    fn from(range: CellRange) -> Self {
        Self {
            ranges: vec![range],
        }
    }
}

impl fmt::Display for Sqref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, range) in self.ranges.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            if range.is_single_cell() {
                write!(f, "{}", range.first())?;
            } else {
                write!(f, "{range}")?;
            }
        }
        Ok(())
    }
}
