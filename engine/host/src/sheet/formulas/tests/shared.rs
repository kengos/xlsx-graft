//! The cells of a shared formula: the formula of the first cell, shifted.

use super::{
    CellFormulas, all_of, at, child, facts, head, normal, not_written, omitted, stated, whole,
};
use crate::formula::FormulaOmitted;
use xlsx_graft_read::{CellFormula, FormulaKind, FormulaText};

#[test]
fn the_relative_references_are_shifted_to_the_cell() {
    assert_eq!(
        all_of(&[
            head("D2", 0, "C2:E4", "C2+$C2+C$2+$C$2"),
            child("E2", 0),
            child("C3", 0),
            child("E4", 0),
        ]),
        facts(&[
            ("D2", stated("C2+$C2+C$2+$C$2")),
            ("E2", stated("D2+$C2+D$2+$C$2")),
            ("C3", stated("B3+$C3+B$2+$C$2")),
            ("E4", stated("D4+$C4+D$2+$C$2")),
        ])
    );
}

#[test]
fn a_cell_outside_the_ref_of_the_first_cell_is_not_written() {
    assert_eq!(
        all_of(&[
            head("C3", 0, "B3:D5", "A1"),
            child("A4", 0),
            child("B4", 0),
            child("E4", 0),
            child("D5", 0),
            child("E5", 0),
            child("C6", 0),
        ]),
        facts(&[
            ("C3", stated("A1")),
            ("A4", not_written("C3")),
            // `A1` moved one column to the left would leave the sheet.
            ("B4", not_written("C3")),
            ("E4", not_written("C3")),
            ("D5", stated("B3")),
            ("E5", not_written("C3")),
            ("C6", not_written("C3")),
        ])
    );
}

#[test]
fn a_shift_that_leaves_the_sheet_is_not_written() {
    assert_eq!(
        all_of(&[head("B2", 0, "A2:B3", "A1"), child("A2", 0), child("B3", 0),]),
        facts(&[
            ("B2", stated("A1")),
            ("A2", not_written("B2")),
            ("B3", stated("A2")),
        ])
    );
}

#[test]
fn a_cell_with_no_first_cell_before_it_is_not_written() {
    let mut no_si = child("A3", 0);
    no_si.shared_index = None;
    let shared = omitted(FormulaOmitted::Shared);
    let mut formulas = CellFormulas::new();
    assert_eq!(
        formulas.row(&[child("A1", 0)], [], |_| true),
        facts(&[("A1", shared.clone())])
    );
    let later = [head("A2", 0, "A1:A9", "B2"), child("A3", 1)];
    assert_eq!(
        formulas.row(&later, [], |_| true),
        facts(&[("A2", stated("B2")), ("A3", shared.clone())])
    );
    assert_eq!(all_of(&[no_si]), facts(&[("A3", shared)]));
}

#[test]
fn each_si_has_its_own_first_cell_and_a_later_one_replaces_it() {
    assert_eq!(
        all_of(&[
            head("A1", 0, "A1:A9", "B1"),
            head("C1", 1, "C1:C9", "D1*2"),
            child("A2", 0),
            child("C2", 1),
            head("A3", 0, "A3:A9", "E3+1"),
            child("A4", 0),
            child("C4", 1),
        ]),
        facts(&[
            ("A1", stated("B1")),
            ("C1", stated("D1*2")),
            ("A2", stated("B2")),
            ("C2", stated("D2*2")),
            ("A3", stated("E3+1")),
            ("A4", stated("E4+1")),
            ("C4", stated("D4*2")),
        ])
    );
}

#[test]
fn a_later_shared_formula_with_text_and_no_ref_forgets_the_first_cell() {
    let cases = [
        (whole("E3+1"), stated("E3+1")),
        (None, omitted(FormulaOmitted::Unreadable)),
        (Some(FormulaText::TooLong), omitted(FormulaOmitted::TooLong)),
    ];
    for (text, own) in cases {
        let mut without_ref = head("A3", 0, "A3:A9", "");
        without_ref.range = None;
        without_ref.text = text;
        assert_eq!(
            all_of(&[head("A1", 0, "A1:A9", "B1"), without_ref, child("A4", 0)]),
            facts(&[
                ("A1", stated("B1")),
                ("A3", own),
                ("A4", omitted(FormulaOmitted::Shared)),
            ])
        );
    }
}

#[test]
fn a_cell_with_no_text_and_no_ref_keeps_the_first_cell() {
    assert_eq!(
        all_of(&[head("A1", 0, "A1:A9", "B1"), child("A2", 0), child("A3", 0),]),
        facts(&[
            ("A1", stated("B1")),
            ("A2", stated("B2")),
            ("A3", stated("B3")),
        ])
    );
}

#[test]
fn a_first_cell_whose_text_cannot_be_shifted_leaves_its_cells_out() {
    let mut none = head("C1", 2, "C1:C2", "");
    none.text = None;
    assert_eq!(
        all_of(&[
            head("A1", 0, "A1:A2", "\"x"),
            head("B1", 1, "B1:B2", "A1 (B2)"),
            none,
            child("A2", 0),
            child("B2", 1),
            child("C2", 2),
        ]),
        facts(&[
            ("A1", stated("\"x")),
            ("B1", stated("A1 (B2)")),
            ("C1", omitted(FormulaOmitted::Unreadable)),
            ("A2", not_written("A1")),
            ("B2", not_written("B1")),
            ("C2", not_written("C1")),
        ])
    );
}

#[test]
fn a_too_long_first_cell_makes_its_cells_too_long_inside_its_ref() {
    let mut long = head("A1", 0, "A1:A2", "");
    long.text = Some(FormulaText::TooLong);
    assert_eq!(
        all_of(&[long, child("A2", 0), child("A3", 0)]),
        facts(&[
            ("A1", omitted(FormulaOmitted::TooLong)),
            ("A2", omitted(FormulaOmitted::TooLong)),
            ("A3", not_written("A1")),
        ])
    );
}

#[test]
fn an_unsafe_character_is_kept_out_of_every_cell_of_the_formula() {
    let unsafe_fact = omitted(FormulaOmitted::UnsafeCharacters);
    assert_eq!(
        all_of(&[head("A1", 0, "A1:A2", "B1&\"\u{7}\""), child("A2", 0)]),
        facts(&[("A1", unsafe_fact.clone()), ("A2", unsafe_fact)])
    );
}

#[test]
fn a_first_cell_that_is_not_asked_for_is_still_remembered() {
    let mut formulas = CellFormulas::new();
    let row = [head("A1", 0, "A1:B9", "C1"), normal("B1", "1")];
    assert_eq!(formulas.row(&row, [], |_| false), vec![]);
    let below = [child("A2", 0), child("B2", 0)];
    assert_eq!(
        formulas.row(&below, [], |cell| cell == at("B2")),
        facts(&[("B2", stated("D2"))])
    );
}

/// The texts an `f` tried in `A3` is written with.
#[derive(Debug, Clone, Copy)]
enum Text {
    Empty,
    Written,
    NotKept,
    TooLong,
}

/// A row of the table of what an `f` does to the first cells before it: every
/// `t`, text, `si` and `ref` of the row, then the facts of `A4`, a cell of
/// `si` 0, and of `C4`, a cell of `si` 1.
type Row = (
    &'static [FormulaKind],
    &'static [Text],
    &'static [Option<u32>],
    &'static [Option<&'static str>],
    super::FormulaFact,
    super::FormulaFact,
);

#[test]
fn an_f_forgets_the_first_cells_it_may_replace() {
    use FormulaKind::{Array, DataTable, Normal, Shared, Unknown};
    use Text::{Empty, NotKept, TooLong, Written};
    const ALL: &[FormulaKind] = &[Normal, Shared, Array, DataTable, Unknown];
    const NOT_SHARED: &[FormulaKind] = &[Normal, Array, DataTable];
    const TEXT: &[Text] = &[Written, NotKept, TooLong];
    const SI: &[Option<u32>] = &[Some(0)];
    const NO_SI: &[Option<u32>] = &[None];
    const EITHER_SI: &[Option<u32>] = &[Some(0), None];
    const REF: &[Option<&str>] = &[Some("A3:A9")];
    const NO_REF: &[Option<&str>] = &[None];
    const EITHER_REF: &[Option<&str>] = &[Some("A3:A9"), None];
    let kept_a = || stated("B4");
    let kept_c = || stated("D4*2");
    let gone = || omitted(FormulaOmitted::Shared);
    let table: [Row; 9] = [
        (ALL, &[Empty], EITHER_SI, EITHER_REF, kept_a(), kept_c()),
        (NOT_SHARED, TEXT, EITHER_SI, EITHER_REF, kept_a(), kept_c()),
        (&[Shared], &[Written], SI, REF, stated("E4+1"), kept_c()),
        (&[Shared], &[NotKept], SI, REF, not_written("A3"), kept_c()),
        (
            &[Shared],
            &[TooLong],
            SI,
            REF,
            omitted(FormulaOmitted::TooLong),
            kept_c(),
        ),
        (&[Shared], TEXT, SI, NO_REF, gone(), kept_c()),
        (&[Shared], TEXT, NO_SI, EITHER_REF, gone(), gone()),
        (&[Unknown], TEXT, SI, EITHER_REF, gone(), kept_c()),
        (&[Unknown], TEXT, NO_SI, EITHER_REF, gone(), gone()),
    ];
    let mut tried = 0;
    for (kinds, texts, indexes, refs, a4, c4) in table {
        for (&kind, &text) in kinds.iter().flat_map(|k| texts.iter().map(move |t| (k, t))) {
            for (&si, &over) in indexes
                .iter()
                .flat_map(|i| refs.iter().map(move |r| (i, r)))
            {
                let in_a3 = CellFormula {
                    kind,
                    text: match text {
                        Empty => whole(""),
                        Written => whole("E3+1"),
                        NotKept => None,
                        TooLong => Some(FormulaText::TooLong),
                    },
                    range: over.map(super::range),
                    shared_index: si,
                    ..child("A3", 0)
                };
                let row = [
                    head("A1", 0, "A1:A9", "B1"),
                    head("C1", 1, "C1:C9", "D1*2"),
                    in_a3,
                    child("A4", 0),
                    child("C4", 1),
                ];
                let asked = |cell| cell == at("A4") || cell == at("C4");
                assert_eq!(
                    CellFormulas::new().row(&row, [], asked),
                    facts(&[("A4", a4.clone()), ("C4", c4.clone())]),
                    "{kind:?} {text:?} {si:?} {over:?}"
                );
                tried += 1;
            }
        }
    }
    // Five kinds, four texts, an `si` or none and a `ref` or none.
    assert_eq!(tried, 80);
}
