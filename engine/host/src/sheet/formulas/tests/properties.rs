//! Random rows: the answers of `CellFormulas` against a search of every
//! formula written before the cell.

use super::{CellFormulas, Facts, FormulaFact, array, result_of, whole, written};
use crate::formula::{FormulaOmitted, StatedFormula};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use xlsx_graft_formula::RelativeFormula;
use xlsx_graft_read::{CellFormula, CellRange, CellRef, FormulaKind, FormulaText};

/// Columns on both sides of the edges of the blocks of 128 columns.
const EDGES: &[u16] = &[
    1, 2, 127, 128, 129, 130, 255, 256, 257, 258, 383, 384, 385, 16_256, 16_257, 16_383, 16_384,
];

fn cell(column: u16, row: u32) -> CellRef {
    CellRef::new(column, row).unwrap()
}

fn edge() -> impl Strategy<Value = u16> {
    prop::sample::select(EDGES)
}

/// Array formulas by their first cell, each with the last cell of its range.
fn arrays() -> impl Strategy<Value = BTreeMap<CellRef, CellRef>> {
    let one = (edge(), 1u32..5, edge(), 0u32..4)
        .prop_map(|(a, row, b, down)| (cell(a.min(b), row), cell(a.max(b), row + down)));
    prop::collection::vec(one, 0..8).prop_map(|list| list.into_iter().collect())
}

/// The array formula that gave the value of `at`, searched among all of
/// `arrays`.
fn searched(arrays: &BTreeMap<CellRef, CellRef>, at: CellRef) -> Option<CellRef> {
    (arrays.iter())
        .filter(|&(&first, &last)| {
            first < at
                && (first.column()..=last.column()).contains(&at.column())
                && (first.row()..=last.row()).contains(&at.row())
        })
        .max_by(|a, b| a.1.row().cmp(&b.1.row()).then(b.0.cmp(a.0)))
        .map(|(&first, _)| first)
}

/// The texts of the random formulas.
fn text() -> impl Strategy<Value = Option<FormulaText>> {
    prop_oneof![
        1 => Just(None),
        1 => Just(Some(FormulaText::TooLong)),
        4 => Just(whole("")),
        4 => prop::sample::select(&["A1", "$B2+C$3", "E5:F6", "\u{7}", "\"x", "A1 (B2)"][..])
            .prop_map(whole),
    ]
}

const KINDS: &[FormulaKind] = &[
    FormulaKind::Normal,
    FormulaKind::Shared,
    FormulaKind::Shared,
    FormulaKind::Shared,
    FormulaKind::Array,
    FormulaKind::Array,
    FormulaKind::DataTable,
    FormulaKind::Unknown,
];

/// A cell of a sheet of 5 columns and 6 rows.
fn small_cell() -> impl Strategy<Value = CellRef> {
    (1u16..6, 1u32..7).prop_map(|(column, row)| cell(column, row))
}

/// Formulas in cell order, their `ref` starting at their cell or not.
fn sheet() -> impl Strategy<Value = BTreeMap<CellRef, CellFormula>> {
    let one = (
        small_cell(),
        prop::sample::select(KINDS),
        text(),
        prop::option::of((prop::bool::ANY, small_cell(), small_cell())),
        prop::option::of(0u32..2),
    )
        .prop_map(|(at, kind, text, over, shared_index)| {
            let range = over.map(|(here, a, b)| {
                if here {
                    CellRange::new(at, cell(a.column().max(at.column()), a.row().max(at.row())))
                } else {
                    CellRange::new(a, b)
                }
            });
            let formula = CellFormula {
                range,
                shared_index,
                ..written(at, kind, text)
            };
            (at, formula)
        });
    prop::collection::vec(one, 0..16).prop_map(|list| list.into_iter().collect())
}

fn contains(range: CellRange, at: CellRef) -> bool {
    range.overlaps(CellRange::new(at, at))
}

/// The formula as a view states it, for the texts of `text`.
fn stating(text: Option<&FormulaText>) -> StatedFormula {
    match text {
        None => StatedFormula::Omitted(FormulaOmitted::Unreadable),
        Some(FormulaText::TooLong) => StatedFormula::Omitted(FormulaOmitted::TooLong),
        Some(FormulaText::Whole(text)) if text.contains('\u{7}') => {
            StatedFormula::Omitted(FormulaOmitted::UnsafeCharacters)
        }
        Some(FormulaText::Whole(text)) => StatedFormula::Stated(text.clone()),
    }
}

/// The formula of a cell of a shared formula with no text of its own,
/// searched among the formulas written before it.
fn shared(sheet: &BTreeMap<CellRef, CellFormula>, formula: &CellFormula) -> FormulaFact {
    let at = formula.cell;
    let own = |formula, shared_from| FormulaFact::Own {
        formula,
        array: None,
        shared_from,
    };
    let not_written = |from| own(StatedFormula::Omitted(FormulaOmitted::Shared), from);
    // The last `f` before the cell that may be a first cell of its `si`.
    let last = formula.shared_index.and_then(|si| {
        sheet.range(..at).rev().map(|(_, f)| f).find(|f| {
            f.text != whole("")
                && matches!(f.kind, FormulaKind::Shared | FormulaKind::Unknown)
                && f.shared_index.is_none_or(|other| other == si)
        })
    });
    // It is the first cell only as a shared formula with an `si` and a `ref`.
    let first = last.filter(|f| f.kind == FormulaKind::Shared && f.shared_index.is_some());
    let Some((first, range)) = first.and_then(|f| Some((f, f.range?))) else {
        return not_written(None);
    };
    let inside = contains(range, at);
    let shifted = match &first.text {
        _ if !inside => return not_written(Some(first.cell)),
        None => return not_written(Some(first.cell)),
        Some(FormulaText::TooLong) => Some(FormulaText::TooLong),
        Some(FormulaText::Whole(text)) => RelativeFormula::read(text.clone())
            .and_then(|read| {
                read.shifted(
                    i64::from(at.column()) - i64::from(first.cell.column()),
                    i64::from(at.row()) - i64::from(first.cell.row()),
                )
            })
            .ok()
            .map(FormulaText::Whole),
    };
    match shifted {
        Some(text) => own(stating(Some(&text)), None),
        None => not_written(Some(first.cell)),
    }
}

/// The fact of `at`, searched in the whole of `sheet`.
fn expected(
    sheet: &BTreeMap<CellRef, CellFormula>,
    valued: &BTreeSet<CellRef>,
    at: CellRef,
) -> Option<FormulaFact> {
    let starts_here = |f: &CellFormula| f.range.filter(|range| range.first() == f.cell);
    let Some(formula) = sheet.get(&at) else {
        let arrays = (sheet.values())
            .filter(|f| f.kind == FormulaKind::Array && f.text != whole(""))
            .filter_map(|f| Some((f.cell, starts_here(f)?.last())))
            .collect();
        let from = searched(&arrays, at).filter(|_| valued.contains(&at))?;
        return Some(FormulaFact::ArrayResult { from });
    };
    let own = |formula, array| FormulaFact::Own {
        formula,
        array,
        shared_from: None,
    };
    let empty = formula.text == whole("");
    let unreadable = StatedFormula::Omitted(FormulaOmitted::Unreadable);
    match formula.kind {
        FormulaKind::DataTable => {
            Some(own(StatedFormula::Omitted(FormulaOmitted::DataTable), None))
        }
        FormulaKind::Shared if empty => Some(shared(sheet, formula)),
        _ if empty => None,
        FormulaKind::Unknown => Some(own(unreadable, None)),
        FormulaKind::Array => Some(match starts_here(formula) {
            Some(range) => own(stating(formula.text.as_ref()), Some(range)),
            None => own(unreadable, None),
        }),
        _ => Some(own(stating(formula.text.as_ref()), None)),
    }
}

/// The facts of the rows of `sheet` and `valued`, one call for each row.
fn read(
    sheet: &BTreeMap<CellRef, CellFormula>,
    valued: &BTreeSet<CellRef>,
    asked: &dyn Fn(CellRef) -> bool,
) -> Facts {
    let mut formulas = CellFormulas::new();
    let rows: BTreeSet<u32> = sheet.keys().chain(valued).map(|cell| cell.row()).collect();
    let found: Facts = (rows.into_iter())
        .flat_map(|row| {
            let in_row = cell(1, row)..=cell(CellRef::MAX_COLUMN, row);
            let written: Vec<CellFormula> = (sheet.range(in_row.clone()))
                .map(|(_, formula)| formula.clone())
                .collect();
            formulas.row(&written, valued.range(in_row).copied(), asked)
        })
        .collect();
    assert!(!formulas.truncated());
    found
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn values_are_from_the_array_a_search_of_every_array_finds(
        arrays in arrays(),
        valued in prop::collection::btree_set((edge(), 1u32..10), 0..60),
    ) {
        let sheet: BTreeMap<CellRef, CellFormula> = (arrays.iter())
            .map(|(&first, &last)| {
                let over = CellRange::new(first, last).to_string();
                (first, array(&first.to_string(), &over, "1"))
            })
            .collect();
        let valued: BTreeSet<CellRef> = (valued.into_iter())
            .map(|(column, row)| cell(column, row))
            .collect();
        let found: Facts = read(&sheet, &valued, &|_| true)
            .into_iter()
            .filter(|(at, _)| !arrays.contains_key(at))
            .collect();
        let searched: Facts = (valued.iter())
            .filter(|at| !arrays.contains_key(at))
            .filter_map(|&at| Some((at, result_of(&searched(&arrays, at)?.to_string()))))
            .collect();
        prop_assert_eq!(found, searched);
    }

    #[test]
    fn random_formulas_give_the_facts_a_search_finds(
        sheet in sheet(),
        valued in prop::collection::btree_set(small_cell(), 0..20),
        asked in prop::collection::btree_set(small_cell(), 0..20),
    ) {
        let all: BTreeSet<CellRef> = sheet.keys().chain(&valued).copied().collect();
        let searched: Facts = (all.iter())
            .filter_map(|&at| Some((at, expected(&sheet, &valued, at)?)))
            .collect();
        let found = read(&sheet, &valued, &|_| true);
        prop_assert_eq!(&found, &searched);
        // Asking for fewer cells changes nothing of the cells still asked.
        let fewer = read(&sheet, &valued, &|cell| asked.contains(&cell));
        let kept: Facts = (found.into_iter())
            .filter(|(at, _)| asked.contains(at))
            .collect();
        prop_assert_eq!(fewer, kept);
    }
}
