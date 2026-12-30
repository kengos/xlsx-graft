//! Properties of `RelativeFormula`. Any string is read without a panic, and a
//! string that is read is returned as it is when shifted by nothing. A
//! formula built of references and other text is shifted to the same formula
//! built with the shifted columns and rows, so every other character stays,
//! and shifting that back gives the first formula.

use crate::{RelativeFormula, Unshiftable};
use proptest::prelude::*;

/// Pieces of any formula, readable or not.
const PIECES: &[&str] = &[
    "A1",
    "$B$2",
    "A$1",
    "$A1",
    "a01",
    "A:C",
    "$A:",
    "1:3",
    "$1",
    ":",
    " ",
    "\n",
    "(",
    " (",
    ")",
    "Sheet1!",
    "'My Sheet'!",
    "S1:S3!",
    "[1]",
    "\"",
    "\"A1\"",
    "'",
    "[",
    "]",
    "SUM",
    "LOG10",
    "XFD1048576",
    "D",
    "5",
    "#REF!",
    "#",
    "!",
    "|",
    ",",
    "+",
    "$",
    "_x0041_",
    "_X0041_",
    "_xD800_",
    "_xlpm.",
    "_xlfn.",
    "_",
    "é",
];

/// Consecutive columns: the column `by` to the right of `COLUMNS[i]` is
/// `COLUMNS[i + by]`.
const COLUMNS: [&str; 7] = ["X", "Y", "Z", "AA", "AB", "AC", "AD"];

/// A part of a built formula.
#[derive(Debug, Clone)]
enum Bit {
    /// Text a shift leaves as it is.
    Text(&'static str),
    /// A column, `$` before it when the first field is true.
    Column(bool, usize),
    /// A row, `$` before it when the first field is true.
    Row(bool, u32),
}

/// The text of `bits` with each column and row that has no `$` moved by
/// `columns` and `rows`.
fn write(bits: &[Bit], columns: i32, rows: i32) -> String {
    bits.iter()
        .map(|bit| match *bit {
            Bit::Text(text) => text.to_owned(),
            Bit::Column(true, at) => format!("${}", COLUMNS[at]),
            Bit::Column(false, at) => COLUMNS[at.wrapping_add_signed(columns as isize)].to_owned(),
            Bit::Row(true, row) => format!("${row}"),
            Bit::Row(false, row) => row.wrapping_add_signed(rows).to_string(),
        })
        .collect()
}

fn column() -> impl Strategy<Value = Bit> {
    (any::<bool>(), 2usize..5).prop_map(|(dollar, at)| Bit::Column(dollar, at))
}

fn row() -> impl Strategy<Value = Bit> {
    (any::<bool>(), 3u32..20).prop_map(|(dollar, row)| Bit::Row(dollar, row))
}

/// A cell, a range of cells, whole columns or whole rows, with or without
/// whitespace around the `:`.
fn reference() -> impl Strategy<Value = Vec<Bit>> {
    let colon = || proptest::sample::select(&[":", " : ", "\n:"][..]).prop_map(Bit::Text);
    prop_oneof![
        (column(), row()).prop_map(|(c, r)| vec![c, r]),
        (column(), row(), column(), row()).prop_map(|(a, b, c, d)| vec![
            a,
            b,
            Bit::Text(":"),
            c,
            d
        ]),
        (column(), colon(), column()).prop_map(|(a, colon, b)| vec![a, colon, b]),
        (row(), colon(), row()).prop_map(|(a, colon, b)| vec![a, colon, b]),
    ]
}

/// One operand: a reference, one with a sheet or a call around it, or text
/// that only looks like one.
fn operand() -> impl Strategy<Value = Vec<Bit>> {
    let before = proptest::sample::select(
        &[
            "",
            "Sheet1!",
            "S!",
            "Jan!",
            "'A1'!",
            "Sheet1:Sheet3!",
            "[1]Sheet1:Sheet3!",
        ][..],
    );
    let call = proptest::sample::select(&["SUM(", "SUM (", "LOG10(", "_xlfn.XLOOKUP("][..]);
    let other = proptest::sample::select(
        &[
            "\"A1:B2\"",
            "Rate",
            "T[A1]",
            "1.5",
            "TRUE",
            "_xlpm.A1",
            "#REF!",
            "{1,2}",
        ][..],
    );
    prop_oneof![
        (before, reference()).prop_map(|(before, mut bits)| {
            bits.insert(0, Bit::Text(before));
            bits
        }),
        (call, reference()).prop_map(|(call, mut bits)| {
            bits.insert(0, Bit::Text(call));
            bits.push(Bit::Text(")"));
            bits
        }),
        other.prop_map(|text| vec![Bit::Text(text)]),
    ]
}

fn built() -> impl Strategy<Value = Vec<Bit>> {
    let operator = proptest::sample::select(&["+", ",", "&", " * ", "<>"][..]);
    proptest::collection::vec((operand(), operator), 1..8).prop_map(|parts| {
        parts
            .into_iter()
            .flat_map(|(mut bits, operator)| {
                bits.push(Bit::Text(operator));
                bits
            })
            .collect()
    })
}

/// The name of a sheet with its `!`, some of them in the form of a column or
/// of a cell without the `!`.
fn sheet() -> impl Strategy<Value = Bit> {
    proptest::sample::select(&["S!", "Jan!", "'S1'!", "Sheet1!"][..]).prop_map(Bit::Text)
}

/// The two ends of a range, of the same form: two cells, or two columns or
/// two rows written alone. Ends of different forms make no formula.
fn ends() -> impl Strategy<Value = (Vec<Bit>, Vec<Bit>)> {
    let cell = || (column(), row()).prop_map(|(c, r)| vec![c, r]);
    let alone = |bit: Bit| vec![bit];
    prop_oneof![
        (cell(), cell()),
        (column().prop_map(alone), column().prop_map(alone)),
        (row().prop_map(alone), row().prop_map(alone)),
    ]
}

proptest! {
    #[test]
    fn a_range_whose_ends_name_their_sheets_keeps_the_sheet_names(
        (first_sheet, last_sheet, (first, last)) in (sheet(), sheet(), ends()),
        columns in -2i32..=2,
        rows in -2i32..=2,
    ) {
        let two_cells = first.len() == 2 && last.len() == 2;
        let mut bits = vec![first_sheet];
        bits.extend(first);
        bits.push(Bit::Text(":"));
        bits.push(last_sheet);
        bits.extend(last);
        let shifted = RelativeFormula::read(write(&bits, 0, 0))
            .and_then(|formula| formula.shifted(columns.into(), rows.into()));
        let expected = Ok(write(&bits, columns, rows));
        // Excel does not write a range of columns or of rows this way.
        let expected = if two_cells { expected } else { Err(Unshiftable::Ambiguous) };
        prop_assert_eq!(shifted, expected);
    }

    #[test]
    fn any_string_read_is_returned_as_it_is_when_shifted_by_nothing(
        pieces in proptest::collection::vec(
            prop_oneof![
                8 => proptest::sample::select(PIECES).prop_map(String::from),
                1 => any::<char>().prop_map(String::from),
            ],
            0..32,
        ),
        columns in any::<i64>(),
        rows in any::<i64>(),
    ) {
        let text = pieces.concat();
        if let Ok(formula) = RelativeFormula::read(text.clone()) {
            prop_assert_eq!(formula.shifted(0, 0), Ok(text));
            // Any difference gives a text or an error, never a panic.
            let _ = formula.shifted(columns, rows);
        }
    }

    #[test]
    fn shifting_moves_the_relative_columns_and_rows_and_nothing_else(
        bits in built(),
        columns in -2i32..=2,
        rows in -2i32..=2,
    ) {
        let first = write(&bits, 0, 0);
        let moved = write(&bits, columns, rows);
        let shifted = RelativeFormula::read(first.clone())
            .and_then(|formula| formula.shifted(columns.into(), rows.into()));
        prop_assert_eq!(shifted, Ok(moved.clone()));
        let back = RelativeFormula::read(moved)
            .and_then(|formula| formula.shifted((-columns).into(), (-rows).into()));
        prop_assert_eq!(back, Ok(first));
    }
}
