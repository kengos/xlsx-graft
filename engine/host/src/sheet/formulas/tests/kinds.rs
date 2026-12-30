//! The fact of one formula as the sheet writes it: its `t`, its text and its
//! `ref`.

use super::{
    CellFormulas, all_of, array, at, child, facts, first_of_array, head, normal, not_written,
    omitted, stated, whole, written,
};
use crate::formula::{FormulaOmitted, StatedFormula};
use xlsx_graft_read::{CellFormula, FormulaKind, FormulaText};

/// The texts a formula may have been read with: absent, too long, empty,
/// plain, with an unsafe character, and past 8,192 UTF-16 code units.
fn texts() -> [Option<FormulaText>; 6] {
    [
        None,
        Some(FormulaText::TooLong),
        whole(""),
        whole("B1"),
        whole("B1&\"\u{7}\""),
        whole(&"1".repeat(8_193)),
    ]
}

/// The facts of `A1` written as `kind` with `over` as its `ref`, for each of
/// `texts`.
fn facts_of(kind: FormulaKind, over: Option<&str>) -> Vec<super::Facts> {
    texts()
        .map(|text| {
            all_of(&[CellFormula {
                range: over.map(super::range),
                ..written(at("A1"), kind, text)
            }])
        })
        .into()
}

/// The facts of `A1` alone.
fn a1(fact: super::FormulaFact) -> super::Facts {
    facts(&[("A1", fact)])
}

#[test]
fn a_normal_formula_is_stated_or_left_out_by_its_text() {
    assert_eq!(
        facts_of(FormulaKind::Normal, None),
        [
            a1(omitted(FormulaOmitted::Unreadable)),
            a1(omitted(FormulaOmitted::TooLong)),
            vec![],
            a1(stated("B1")),
            a1(omitted(FormulaOmitted::UnsafeCharacters)),
            a1(omitted(FormulaOmitted::TooLong)),
        ]
    );
}

#[test]
fn a_formula_of_an_unknown_kind_is_unreadable_whatever_its_text() {
    let unreadable = a1(omitted(FormulaOmitted::Unreadable));
    assert_eq!(
        facts_of(FormulaKind::Unknown, Some("A1:A2")),
        [
            unreadable.clone(),
            unreadable.clone(),
            vec![],
            unreadable.clone(),
            unreadable.clone(),
            unreadable,
        ]
    );
}

#[test]
fn a_data_table_is_left_out_as_one_whatever_its_text() {
    let table = a1(omitted(FormulaOmitted::DataTable));
    assert_eq!(facts_of(FormulaKind::DataTable, None), vec![table; 6]);
}

#[test]
fn an_array_formula_whose_range_starts_at_its_cell_has_the_range() {
    let of = |formula| a1(first_of_array(formula, "A1:B2"));
    assert_eq!(
        facts_of(FormulaKind::Array, Some("A1:B2")),
        [
            of(StatedFormula::Omitted(FormulaOmitted::Unreadable)),
            of(StatedFormula::Omitted(FormulaOmitted::TooLong)),
            vec![],
            of(StatedFormula::Stated("B1".to_owned())),
            of(StatedFormula::Omitted(FormulaOmitted::UnsafeCharacters)),
            of(StatedFormula::Omitted(FormulaOmitted::TooLong)),
        ]
    );
}

#[test]
fn an_array_formula_without_a_range_from_its_cell_is_unreadable() {
    let unreadable = a1(omitted(FormulaOmitted::Unreadable));
    let expected = [
        unreadable.clone(),
        unreadable.clone(),
        vec![],
        unreadable.clone(),
        unreadable.clone(),
        unreadable,
    ];
    assert_eq!(facts_of(FormulaKind::Array, None), expected);
    assert_eq!(facts_of(FormulaKind::Array, Some("A2:A3")), expected);
    assert_eq!(facts_of(FormulaKind::Array, Some("B1:B3")), expected);
}

#[test]
fn an_array_formula_that_is_empty_or_whose_ref_starts_elsewhere_gives_no_value() {
    let mut formulas = CellFormulas::new();
    let first = [array("A1", "A1:A9", ""), array("B1", "C1:C9", "1")];
    assert_eq!(
        formulas.row(&first, [], |_| true),
        facts(&[("B1", omitted(FormulaOmitted::Unreadable))])
    );
    let values = [at("A2"), at("B2"), at("C2")];
    assert_eq!(formulas.row(&[], values, |_| true), vec![]);
}

#[test]
fn a_shared_formula_with_text_and_no_ref_or_no_si_is_not_a_first_cell() {
    let mut no_ref = head("A1", 0, "A1:A9", "B1");
    no_ref.range = None;
    let mut no_si = head("C1", 0, "A1:C9", "B1");
    no_si.shared_index = None;
    let mut not_shared = head("D1", 0, "A1:D9", "B1");
    not_shared.kind = FormulaKind::Normal;
    assert_eq!(
        all_of(&[no_ref, no_si, not_shared, child("A2", 0)]),
        facts(&[
            ("A1", stated("B1")),
            ("C1", stated("B1")),
            ("D1", stated("B1")),
            ("A2", omitted(FormulaOmitted::Shared)),
        ])
    );
}

#[test]
fn a_first_cell_of_a_shared_formula_is_returned_as_written() {
    let mut none = head("A1", 0, "A1:A2", "");
    none.text = None;
    let mut long = head("B1", 1, "B1:B2", "");
    long.text = Some(FormulaText::TooLong);
    let unsafe_text = head("C1", 2, "C1:C2", "\u{7}");
    assert_eq!(
        all_of(&[none, long, unsafe_text, normal("D1", "1"), child("A2", 0)]),
        facts(&[
            ("A1", omitted(FormulaOmitted::Unreadable)),
            ("B1", omitted(FormulaOmitted::TooLong)),
            ("C1", omitted(FormulaOmitted::UnsafeCharacters)),
            ("D1", stated("1")),
            ("A2", not_written("A1")),
        ])
    );
}
