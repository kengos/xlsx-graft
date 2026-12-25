//! The column and row of a word of a reference, the letters of a column, and
//! the extent of the columns or rows that a shift moves.

use crate::Span;
use crate::facts::word::column_number;

/// The column or the row of a word.
#[derive(Debug, Clone, Copy)]
pub(super) struct Part {
    /// Its letters or digits, without the `$`.
    pub(super) span: Span,
    /// Whether it has no `$`, so that a shift moves it.
    pub(super) relative: bool,
    /// The number of the column or the row, `A` and `1` being 1.
    pub(super) number: u32,
}

/// A word of a reference: a cell (`$A1`), a column (`A`) or a row (`$1`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Word {
    pub(super) column: Option<Part>,
    pub(super) row: Option<Part>,
}

impl Word {
    /// The word of a reference that starts at byte `start` of `text`.
    pub(super) fn read(text: &str, start: usize) -> Self {
        let column = part(text, start, u8::is_ascii_alphabetic, column_number);
        let at = column.map_or(start, |column| column.span.end);
        let row = part(text, at, u8::is_ascii_digit, |digits| {
            digits.parse().unwrap_or(0)
        });
        Self { column, row }
    }
}

/// The smallest and the largest number of the relative columns, or of the
/// relative rows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Extent {
    first: u32,
    last: u32,
}

impl Extent {
    /// `extent` widened to hold the number of `part`, when `part` is
    /// relative.
    pub(super) fn with(extent: Option<Self>, part: Option<Part>) -> Option<Self> {
        let Some(number) = part.filter(|part| part.relative).map(|part| part.number) else {
            return extent;
        };
        Some(extent.map_or(
            Self {
                first: number,
                last: number,
            },
            |extent| Self {
                first: extent.first.min(number),
                last: extent.last.max(number),
            },
        ))
    }

    /// Whether every number of `extent` stays from 1 to `max` when `by` is
    /// added to it.
    pub(super) fn fits(extent: Option<Self>, by: i64, max: u32) -> bool {
        extent.is_none_or(|extent| {
            i64::from(extent.first).saturating_add(by) >= 1
                && i64::from(extent.last).saturating_add(by) <= i64::from(max)
        })
    }
}

/// The `$`, if any, and the run of the bytes `keep` keeps at byte `at` of
/// `text`, or `None` when that run is empty.
fn part(
    text: &str,
    at: usize,
    keep: impl Fn(&u8) -> bool,
    number: impl Fn(&str) -> u32,
) -> Option<Part> {
    let rest = text.get(at..)?;
    let name = rest.strip_prefix('$');
    let relative = name.is_none();
    let name = name.unwrap_or(rest);
    let len = name.bytes().take_while(|b| keep(b)).count();
    let start = at.saturating_add(rest.len().saturating_sub(name.len()));
    let span = Span {
        start,
        end: start.saturating_add(len),
    };
    let number = number(name.get(..len)?);
    (len > 0).then_some(Part {
        span,
        relative,
        number,
    })
}

/// The letters of the column `number`, `A` for 1. `number` is from 1 to the
/// last column.
pub(super) fn column_name(mut number: u32) -> String {
    let mut letters = Vec::new();
    while let Some(zero_based) = number.checked_sub(1) {
        letters.push(char::from(b'A'.saturating_add((zero_based % 26) as u8)));
        number = zero_based / 26;
    }
    letters.iter().rev().collect()
}
