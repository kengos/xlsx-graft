//! Each limit, at its largest admitted value and one past it.

use super::{
    CellFormulas, Facts, FormulaFact, array, at, child, facts, first_of_array, head, normal,
    not_written, omitted, result_of, stated, written,
};
use crate::formula::{FormulaOmitted, StatedFormula};
use xlsx_graft_read::{CellFormula, CellRange, CellRef, FormulaKind, FormulaText};

/// The `n`th cell of a sheet from 0, going right and then down, `columns` of
/// them to a row.
fn nth(n: usize, columns: usize) -> CellRef {
    let column = u16::try_from(n % columns + 1).unwrap();
    CellRef::new(column, u32::try_from(n / columns + 1).unwrap()).unwrap()
}

/// A string literal of `bytes` bytes.
fn literal(bytes: usize) -> String {
    format!("\"{}\"", "a".repeat(bytes - 2))
}

#[test]
fn a_first_cell_of_8_192_utf_16_units_is_shared_and_one_of_8_193_is_not() {
    // Two units for each of the 4,095 characters, and two quotes.
    let admitted = format!("\"{}\"", "😀".repeat(4_095));
    let past = format!("\"{}a\"", "😀".repeat(4_095));
    let mut formulas = CellFormulas::new();
    let row = [
        head("A1", 0, "A1:A2", &admitted),
        head("B1", 1, "B1:B2", &past),
        child("A2", 0),
        child("B2", 1),
    ];
    let too_long = omitted(FormulaOmitted::TooLong);
    assert_eq!(
        formulas.row(&row, [], |_| true),
        facts(&[
            ("A1", stated(&admitted)),
            ("B1", too_long.clone()),
            ("A2", stated(&admitted)),
            ("B2", too_long),
        ])
    );
    assert!(!formulas.truncated());
}

#[test]
fn a_too_long_first_cell_stays_too_long_where_its_shifted_formula_would_fit() {
    // 8,193 units in `C1`, one fewer with `Z2` in the place of `AA1` in `B2`.
    let text = format!("AA1&{}", literal(8_189));
    let too_long = omitted(FormulaOmitted::TooLong);
    assert_eq!(
        CellFormulas::new().row(&[head("C1", 0, "A1:C2", &text), child("B2", 0)], [], |_| {
            true
        }),
        facts(&[("C1", too_long.clone()), ("B2", too_long)])
    );
}

#[test]
fn a_shifted_formula_is_held_to_8_192_utf_16_units() {
    // 8,192 units, one more with `A10` in the place of `A9`.
    let text = format!("A9&{}", literal(8_189));
    let right = format!("B9&{}", literal(8_189));
    let formulas = [
        head("B1", 0, "B1:C2", &text),
        child("C1", 0),
        child("B2", 0),
    ];
    assert_eq!(
        CellFormulas::new().row(&formulas, [], |_| true),
        facts(&[
            ("B1", stated(&text)),
            ("C1", stated(&right)),
            ("B2", omitted(FormulaOmitted::TooLong)),
        ])
    );
}

/// The first cell of the shared formula `si` in `cell`, over that cell only.
fn lone_head(cell: CellRef, si: u32, text: &str) -> CellFormula {
    CellFormula {
        range: Some(CellRange::new(cell, cell)),
        shared_index: Some(si),
        ..written(cell, FormulaKind::Shared, super::whole(text))
    }
}

/// The fact of a cell in row 100 of the shared formula `si`, outside the ref
/// of every first cell in these tests: the first cell it names, if one is remembered.
fn probe(formulas: &mut CellFormulas, si: u32) -> FormulaFact {
    let mut found = formulas.row(&[child("A100", si)], [], |_| true);
    found.remove(0).1
}

#[test]
fn the_65_537th_first_cell_is_not_remembered_and_a_replaced_one_frees_its_place() {
    let heads: Vec<CellFormula> = (0..65_536)
        .map(|n| lone_head(nth(n, 16_384), u32::try_from(n).unwrap(), "1"))
        .collect();
    let mut formulas = CellFormulas::new();
    formulas.row(&heads, [], |_| false);
    let unknown = omitted(FormulaOmitted::Shared);
    assert_eq!(probe(&mut formulas, 65_535), not_written("XFD4"));
    formulas.row(&[lone_head(at("A5"), 65_536, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 65_536), unknown);
    formulas.row(&[lone_head(at("B5"), 0, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 0), not_written("B5"));
    formulas.row(&[lone_head(at("C5"), 65_536, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 65_536), unknown);
    assert!(!formulas.truncated());
}

/// A shared formula `si` in `cell` with text and no `ref`.
fn without_ref(cell: &str, si: u32) -> CellFormula {
    CellFormula {
        range: None,
        ..lone_head(at(cell), si, "1")
    }
}

#[test]
fn a_shared_formula_with_no_ref_frees_the_place_of_the_first_cell() {
    let heads: Vec<CellFormula> = (0..65_536)
        .map(|n| lone_head(nth(n, 16_384), u32::try_from(n).unwrap(), "1"))
        .collect();
    let mut formulas = CellFormulas::new();
    formulas.row(&heads, [], |_| false);
    formulas.row(&[without_ref("A5", 0)], [], |_| false);
    assert_eq!(probe(&mut formulas, 0), omitted(FormulaOmitted::Shared));
    formulas.row(&[lone_head(at("B5"), 65_536, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 65_536), not_written("B5"));
}

/// A string literal of `bytes` bytes, in about half as many characters.
fn wide_literal(bytes: usize) -> String {
    let text = bytes - 2;
    format!("\"{}{}\"", "é".repeat(text / 2), "a".repeat(text % 2))
}

/// A `CellFormulas` whose first cells hold 4,194,304 bytes of text: `si` 0
/// one byte in `A1`, `si` 1 to 1,023 4,096 bytes each, and `si` 1,024 4,095.
fn full_of_text() -> CellFormulas {
    let long = wide_literal(4_096);
    assert_eq!(long.len(), 4_096);
    let mut heads = vec![lone_head(nth(0, 16_384), 0, "1")];
    heads
        .extend((1..1_024).map(|si| lone_head(nth(si, 16_384), u32::try_from(si).unwrap(), &long)));
    heads.push(lone_head(nth(1_024, 16_384), 1_024, &wide_literal(4_095)));
    let mut formulas = CellFormulas::new();
    formulas.row(&heads, [], |_| false);
    formulas
}

#[test]
fn a_first_cell_past_4_194_304_bytes_of_text_is_not_remembered() {
    let unknown = omitted(FormulaOmitted::Shared);
    let mut formulas = full_of_text();
    assert_eq!(probe(&mut formulas, 1_024), not_written("AMK1"));
    formulas.row(&[lone_head(at("A2"), 2_000, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 2_000), unknown);
    // A first cell whose text was not kept adds nothing to the bytes held.
    let mut long = lone_head(at("B2"), 2_001, "");
    long.text = Some(FormulaText::TooLong);
    let mut none = lone_head(at("C2"), 2_002, "");
    none.text = None;
    formulas.row(&[long, none, lone_head(at("D2"), 2_003, "\"x")], [], |_| {
        false
    });
    assert_eq!(probe(&mut formulas, 2_001), not_written("B2"));
    assert_eq!(probe(&mut formulas, 2_002), not_written("C2"));
    assert!(!formulas.truncated());
}

#[test]
fn a_shared_formula_with_no_ref_frees_the_bytes_of_the_first_cell() {
    let mut formulas = full_of_text();
    formulas.row(&[without_ref("A2", 1)], [], |_| false);
    assert_eq!(probe(&mut formulas, 1), omitted(FormulaOmitted::Shared));
    formulas.row(&[lone_head(at("B2"), 2_000, &literal(4_096))], [], |_| {
        false
    });
    assert_eq!(probe(&mut formulas, 2_000), not_written("B2"));
}

#[test]
fn replacing_a_first_cell_frees_its_bytes() {
    let mut formulas = full_of_text();
    formulas.row(&[lone_head(at("A2"), 1, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 1), not_written("A2"));
    // 4,095 bytes are free, fewer than the 4,096 of a text of 2,049
    // characters.
    let wider = lone_head(at("B1"), 1_999, &wide_literal(4_096));
    formulas.row(&[wider], [], |_| false);
    assert_eq!(probe(&mut formulas, 1_999), omitted(FormulaOmitted::Shared));
    formulas.row(&[lone_head(at("B2"), 2_000, &literal(4_095))], [], |_| {
        false
    });
    assert_eq!(probe(&mut formulas, 2_000), not_written("B2"));
    formulas.row(&[lone_head(at("C2"), 2_001, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 2_001), omitted(FormulaOmitted::Shared));
}

#[test]
fn a_first_cell_whose_text_cannot_be_shifted_holds_no_bytes() {
    let mut formulas = full_of_text();
    // 4,096 bytes with a string left open, in the place of 4,096 bytes.
    let open = format!("\"{}", "a".repeat(4_095));
    formulas.row(&[lone_head(at("A2"), 1, &open)], [], |_| false);
    assert_eq!(probe(&mut formulas, 1), not_written("A2"));
    formulas.row(&[lone_head(at("B2"), 2_000, &literal(4_096))], [], |_| {
        false
    });
    assert_eq!(probe(&mut formulas, 2_000), not_written("B2"));
}

#[test]
fn a_first_cell_too_long_to_share_holds_no_bytes() {
    let mut formulas = full_of_text();
    // 8,193 units in the place of 4,096 bytes.
    let long = "1".repeat(8_193);
    formulas.row(&[lone_head(at("A2"), 1, &long)], [], |_| false);
    assert_eq!(probe(&mut formulas, 1), not_written("A2"));
    formulas.row(&[lone_head(at("B2"), 2_000, &literal(4_096))], [], |_| {
        false
    });
    assert_eq!(probe(&mut formulas, 2_000), not_written("B2"));
}

/// A shared formula in `cell` with text and no `si`.
fn without_si(cell: &str) -> CellFormula {
    CellFormula {
        shared_index: None,
        ..lone_head(at(cell), 0, "1")
    }
}

#[test]
fn a_shared_formula_with_no_si_frees_every_place_and_every_byte() {
    let heads: Vec<CellFormula> = (0..65_536)
        .map(|n| lone_head(nth(n, 16_384), u32::try_from(n).unwrap(), "1"))
        .collect();
    let mut formulas = CellFormulas::new();
    formulas.row(&heads, [], |_| false);
    formulas.row(&[without_si("A5")], [], |_| false);
    assert_eq!(probe(&mut formulas, 0), omitted(FormulaOmitted::Shared));
    formulas.row(&[lone_head(at("B5"), 65_536, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 65_536), not_written("B5"));

    let mut formulas = full_of_text();
    formulas.row(&[without_si("A2")], [], |_| false);
    assert_eq!(probe(&mut formulas, 1), omitted(FormulaOmitted::Shared));
    formulas.row(&[lone_head(at("B2"), 2_000, &literal(4_096))], [], |_| {
        false
    });
    assert_eq!(probe(&mut formulas, 2_000), not_written("B2"));
}

#[test]
fn a_later_first_cell_that_cannot_be_remembered_leaves_no_earlier_one() {
    let mut formulas = full_of_text();
    let again = head("A2", 0, "A2:A9", "22");
    assert_eq!(
        formulas.row(&[again, child("A3", 0)], [], |_| true),
        facts(&[
            ("A2", stated("22")),
            ("A3", omitted(FormulaOmitted::Shared)),
        ])
    );
    // The byte of the earlier first cell is free.
    formulas.row(&[lone_head(at("A4"), 2_000, "1")], [], |_| false);
    assert_eq!(probe(&mut formulas, 2_000), not_written("A4"));
}

/// A formula of 8,000 characters, 8,100 UTF-16 code units and 16,200 bytes.
fn long_text() -> String {
    format!("{}{}", "😀".repeat(100), "é".repeat(7_900))
}

/// `count` formulas of [`long_text`] each, from `A1` down.
fn long_formulas(count: u32) -> Vec<CellFormula> {
    let text = long_text();
    (1..=count)
        .map(|row| normal(&format!("A{row}"), &text))
        .collect()
}

#[test]
fn formulas_of_1_000_000_characters_are_returned_and_one_more_is_not() {
    let mut formulas = CellFormulas::new();
    let found = formulas.row(&long_formulas(125), [], |_| true);
    let expected: Facts = (1..=125)
        .map(|row| (at(&format!("A{row}")), stated(&long_text())))
        .collect();
    assert_eq!(found, expected);
    assert!(!formulas.truncated());
    let limit = omitted(FormulaOmitted::Limit);
    assert_eq!(
        formulas.row(&[normal("A126", "1")], [], |_| true),
        facts(&[("A126", limit)])
    );
    assert!(formulas.truncated());
}

#[test]
fn past_the_characters_the_other_reasons_come_before_the_limit() {
    let mut formulas = CellFormulas::new();
    formulas.row(&long_formulas(124), [], |_| true);
    let short = "1".repeat(7_999);
    let limit = omitted(FormulaOmitted::Limit);
    // 999,999 characters, then two more, then one that would have fitted.
    let row = [
        normal("A125", &short),
        normal("B125", "22"),
        normal("C125", "1"),
    ];
    assert_eq!(
        formulas.row(&row, [], |_| true),
        facts(&[
            ("A125", stated(&short)),
            ("B125", limit.clone()),
            ("C125", limit.clone()),
        ])
    );
    let mut long = normal("C126", "");
    long.text = Some(FormulaText::TooLong);
    let table = written(at("D126"), FormulaKind::DataTable, super::whole(""));
    let row = [
        head("A126", 0, "A126:A127", "1"),
        normal("B126", "\u{7}"),
        long,
        table,
        normal("E126", ""),
        child("A127", 0),
        child("B127", 9),
    ];
    assert_eq!(
        formulas.row(&row, [], |_| true),
        facts(&[
            ("A126", limit.clone()),
            ("B126", omitted(FormulaOmitted::UnsafeCharacters)),
            ("C126", omitted(FormulaOmitted::TooLong)),
            ("D126", omitted(FormulaOmitted::DataTable)),
            ("A127", limit),
            ("B127", omitted(FormulaOmitted::Shared)),
        ])
    );
}

#[test]
fn formulas_of_cells_that_are_not_asked_for_are_not_counted() {
    let mut formulas = CellFormulas::new();
    formulas.row(&long_formulas(126), [], |_| false);
    assert_eq!(
        formulas.row(&[normal("A127", "1")], [], |_| true),
        facts(&[("A127", stated("1"))])
    );
    assert!(!formulas.truncated());
}

/// The first cell `A1` of a shared formula of 4,096 bytes with an unsafe
/// character and nothing to shift, over `A1:A5000`, and its cells from `A2`
/// to the row `last`.
fn unsafe_shared(last: u32) -> Vec<CellFormula> {
    // 4,096 bytes in 2,052 characters.
    let text = format!("$A$1&\"\u{7}{}\"", "é".repeat(2_044));
    assert_eq!(text.len(), 4_096);
    assert_eq!(text.chars().count(), 2_052);
    let mut row = vec![head("A1", 0, "A1:A5000", &text)];
    row.extend((2..=last).map(|n| child(&format!("A{n}"), 0)));
    row
}

#[test]
fn shifted_formulas_of_16_777_216_bytes_are_written_and_no_more() {
    let unsafe_fact = omitted(FormulaOmitted::UnsafeCharacters);
    let mut formulas = CellFormulas::new();
    // The 4,096 cells from `A2` to `A4097` take 16,777,216 bytes.
    let found = formulas.row(&unsafe_shared(4_097), [], |_| true);
    let expected: Facts = (1..=4_097)
        .map(|row| (at(&format!("A{row}")), unsafe_fact.clone()))
        .collect();
    assert_eq!(found, expected);
    assert!(!formulas.truncated());
    let mut long = head("C4098", 2, "C4098:C4099", "");
    long.text = Some(FormulaText::TooLong);
    let row = [child("A4098", 0), normal("B4098", "1"), long];
    assert_eq!(
        formulas.row(&row, [], |_| true),
        facts(&[
            ("A4098", omitted(FormulaOmitted::Limit)),
            ("B4098", stated("1")),
            ("C4098", omitted(FormulaOmitted::TooLong)),
        ])
    );
    assert!(formulas.truncated());
    assert_eq!(
        formulas.row(&[child("B4099", 0), child("C4099", 2)], [], |_| true),
        facts(&[
            ("B4099", not_written("A1")),
            ("C4099", omitted(FormulaOmitted::TooLong)),
        ])
    );
}

/// `count` array formulas of two cells each, 8,192 to a row.
fn pairs(count: usize) -> Vec<CellFormula> {
    (0..count)
        .map(|n| {
            let column = u16::try_from(n % 8_192 * 2 + 1).unwrap();
            let row = u32::try_from(n / 8_192 + 1).unwrap();
            let first = CellRef::new(column, row).unwrap();
            CellFormula {
                range: Some(CellRange::new(
                    first,
                    CellRef::new(column + 1, row).unwrap(),
                )),
                ..written(first, FormulaKind::Array, super::whole("1"))
            }
        })
        .collect()
}

#[test]
fn the_65_537th_array_range_is_not_remembered() {
    let one = || StatedFormula::Stated("1".to_owned());
    let mut formulas = CellFormulas::new();
    formulas.row(&pairs(65_535), [], |_| false);
    let last = [array("A9", "A9:A10", "1"), array("B9", "B9", "1")];
    assert_eq!(
        formulas.row(&last, [], |_| true),
        facts(&[
            ("A9", first_of_array(one(), "A9:A10")),
            ("B9", first_of_array(one(), "B9")),
        ])
    );
    assert!(!formulas.truncated());
    assert_eq!(
        formulas.row(&[array("C9", "C9:C10", "1")], [], |_| true),
        facts(&[("C9", first_of_array(one(), "C9:C10"))])
    );
    assert!(formulas.truncated());
    assert_eq!(
        formulas.row(&[], [at("A10"), at("C10")], |_| true),
        facts(&[("A10", result_of("A9"))])
    );
}

#[test]
fn array_ranges_of_one_cell_are_not_counted() {
    let lone: Vec<CellFormula> = (0..65_536)
        .map(|n| {
            let cell = nth(n, 16_384);
            CellFormula {
                range: Some(CellRange::new(cell, cell)),
                ..written(cell, FormulaKind::Array, super::whole("1"))
            }
        })
        .collect();
    let mut formulas = CellFormulas::new();
    formulas.row(&lone, [], |_| false);
    formulas.row(&[array("A5", "A5:A6", "1")], [], |_| false);
    assert_eq!(
        formulas.row(&[], [at("A6")], |_| true),
        facts(&[("A6", result_of("A5"))])
    );
    assert!(!formulas.truncated());
}

#[test]
fn first_cells_past_their_count_do_not_truncate() {
    let heads: Vec<CellFormula> = (0..65_537)
        .map(|n| lone_head(nth(n, 16_384), u32::try_from(n).unwrap(), "1"))
        .collect();
    let mut formulas = CellFormulas::new();
    formulas.row(&heads, [], |_| false);
    assert_eq!(
        probe(&mut formulas, 65_536),
        omitted(FormulaOmitted::Shared)
    );
    assert!(!formulas.truncated());
}
