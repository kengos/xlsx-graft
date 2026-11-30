//! The rows of the sheet `Rows` and the cell formats they use: [`rows`]
//! writes [`ROWS`] rows of 14 columns, A to N.
//!
//! - A: the label `row <n>`, a string.
//! - B: a string that needs a `_xHHHH_` escape, a line break, or neither
//!   (the cells of [`STRINGS`], in turn).
//! - C: a string past 32,767 UTF-16 code units on every 1,000th row, which
//!   the writer cuts, and a short string on the others.
//! - D: an integer, E: a decimal, F: a negative number, G: a large number.
//! - H: a boolean, I: an error value (each of [`ERRORS`] in turn).
//! - J, K, L, M: a date, a time, a date-time and an elapsed time, each with
//!   the cell format of [`Formats`].
//! - N: no value, the cell format of a date.
//!
//! Every [`TALL_EVERY`]th row is [`TALL`] points high. [`rows`] can also end
//! the rows with a row that has a height and no cell, [`TAIL_ROW`]
//! ([`TAIL_HEIGHT`] points high).

use std::error::Error;
use xlsx_graft_cell::{CellValue, Date, DateSystem, DateTime, Elapsed, ErrorValue, Time};
use xlsx_graft_spool::SpoolFactory;
use xlsx_graft_style::{DATE, DATE_TIME, ELAPSED, Style, StylesEdit, TIME};
use xlsx_graft_write::{Row, RowCell, RowsWriter, SpooledRows};

/// How many rows the sheet has.
pub(super) const ROWS: u32 = 5_000;

/// The rows whose number is a multiple of this have the height [`TALL`].
pub(super) const TALL_EVERY: u32 = 500;

/// The height, in points, of the rows [`TALL_EVERY`] apart.
pub(super) const TALL: f64 = 30.0;

/// The row of the last row `rows` writes when it is asked to end with a row
/// that has a height and no cell: two rows after the last row with cells.
pub(super) const TAIL_ROW: u32 = ROWS + 2;

/// The height, in points, of the row [`TAIL_ROW`].
pub(super) const TAIL_HEIGHT: f64 = 40.0;

/// The size the rows are held at in memory before they go to a scratch file.
const SPILL_AT: u64 = 64 * 1024;

/// Strings of column B: a plain one, escapes the cell writer makes
/// (`_x0041_` is written `_x005F_x0041_`, a control character `_x0001_`),
/// a line break and a non-BMP character.
const STRINGS: [&str; 6] = [
    "plain",
    "_x0041_ is not an A",
    "control \u{1} and \u{1f}",
    "first line\nsecond line",
    " padded ",
    "emoji \u{1F600} and \u{65E5}\u{672C}",
];

/// The error values of column I, in turn.
const ERRORS: [ErrorValue; 7] = [
    ErrorValue::Null,
    ErrorValue::DivZero,
    ErrorValue::Value,
    ErrorValue::Ref,
    ErrorValue::Name,
    ErrorValue::Num,
    ErrorValue::NotAvailable,
];

/// The cell formats of columns J to N, as indexes into `cellXfs`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Formats {
    date: u32,
    time: u32,
    date_time: u32,
    elapsed: u32,
}

impl Formats {
    /// Adds a cell format for each of a date, a time, a date-time and an
    /// elapsed time to `styles`, and returns their indexes.
    pub(super) fn add(styles: &mut StylesEdit) -> Result<Self, Box<dyn Error>> {
        let mut add = |code: &str| styles.cell_format(0, &Style::number_format(code));
        Ok(Self {
            date: add(DATE)?,
            time: add(TIME)?,
            date_time: add(DATE_TIME)?,
            elapsed: add(ELAPSED)?,
        })
    }
}

/// The dates, times and date-times of columns J, K and L. Row `n` takes the
/// item at `n` modulo the length of each list.
struct Clock {
    dates: Vec<Date>,
    times: Vec<Time>,
    date_times: Vec<DateTime>,
}

impl Clock {
    fn new() -> Result<Self, Box<dyn Error>> {
        let dates = ["1900-03-01", "1999-12-31", "2024-02-29", "9999-12-31"];
        let times = ["00:00:00", "12:34:56.789", "23:59:59.999"];
        let date_times = ["1900-03-01T00:00:00", "2024-02-29T12:34:56.789"];
        Ok(Self {
            dates: dates
                .into_iter()
                .map(Date::from_iso)
                .collect::<Result<_, _>>()?,
            times: times
                .into_iter()
                .map(Time::from_iso)
                .collect::<Result<_, _>>()?,
            date_times: (date_times.into_iter())
                .map(DateTime::from_iso)
                .collect::<Result<_, _>>()?,
        })
    }
}

/// The item of `items` that row `n` takes.
fn turn<T: Copy>(items: &[T], n: u32) -> Option<T> {
    let at = usize::try_from(n).ok()?.checked_rem(items.len())?;
    items.get(at).copied()
}

/// The rows, written with a `RowsWriter` that holds them in scratch files
/// from `spools` past [`SPILL_AT`] bytes, and, when `tail` is set, the row
/// [`TAIL_ROW`] that has a height and no cell.
pub(super) fn rows(
    spools: &mut dyn SpoolFactory,
    formats: &Formats,
    tail: bool,
) -> Result<SpooledRows, Box<dyn Error>> {
    let system = DateSystem::Compatibility1900;
    let clock = Clock::new()?;
    // A string whose 32,767th UTF-16 code unit is the first half of a
    // surrogate pair: cutting the string must not split the surrogate pair.
    let long = format!("{}\u{1F600} and the rest", "x".repeat(32_766));
    let mut writer = RowsWriter::new(spools, SPILL_AT, system);
    for n in 1..=ROWS {
        let label = format!("row {n}");
        let cells = cells(n, &label, &long, formats, &clock, system)?;
        let mut row = Row::new(n, &cells);
        row.height = n.is_multiple_of(TALL_EVERY).then_some(TALL);
        writer.push(&row)?;
    }
    if tail {
        let mut row = Row::new(TAIL_ROW, &[]);
        row.height = Some(TAIL_HEIGHT);
        writer.push(&row)?;
    }
    Ok(writer.finish()?)
}

/// The cells of row `n`, in columns A to N.
fn cells<'a>(
    n: u32,
    label: &'a str,
    long: &'a str,
    formats: &Formats,
    clock: &Clock,
    system: DateSystem,
) -> Result<Vec<RowCell<'a>>, Box<dyn Error>> {
    let number = f64::from(n);
    let text = turn(&STRINGS, n).ok_or("no strings")?;
    let long = if n.is_multiple_of(1_000) {
        long
    } else {
        "short"
    };
    let error = turn(&ERRORS, n).ok_or("no error values")?;
    let elapsed = Elapsed::from_serial(number * 0.25, system).ok_or("elapsed time out of range")?;
    let column = RowCell::new;
    Ok(vec![
        column(1, None, CellValue::String(label)),
        column(2, None, CellValue::String(text)),
        column(3, None, CellValue::String(long)),
        column(4, None, CellValue::Integer(i64::from(n) * 1_000)),
        column(5, None, CellValue::Number(number * 0.37)),
        column(6, None, CellValue::Number(-number / 8.0)),
        column(7, None, CellValue::Number(number * 1.0e12 + 0.5)),
        column(8, None, CellValue::Bool(n.is_multiple_of(2))),
        column(9, None, CellValue::Error(error)),
        column(
            10,
            Some(formats.date),
            CellValue::Date(turn(&clock.dates, n).ok_or("no dates")?),
        ),
        column(
            11,
            Some(formats.time),
            CellValue::Time(turn(&clock.times, n).ok_or("no times")?),
        ),
        column(
            12,
            Some(formats.date_time),
            CellValue::DateTime(turn(&clock.date_times, n).ok_or("no date-times")?),
        ),
        column(13, Some(formats.elapsed), CellValue::Elapsed(elapsed)),
        column(14, Some(formats.date), CellValue::Empty),
    ])
}
