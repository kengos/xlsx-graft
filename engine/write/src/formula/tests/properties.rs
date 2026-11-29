//! Properties of `prepare`:
//!
//! - a call written with any prefix and letter case has the table's prefix in
//!   the prepared text and is read back as the same function;
//! - a formula with no function of the table is returned unchanged;
//! - the parameters of a generated LET or LAMBDA are read back from the
//!   prepared text as `_xlpm.` words: no word that refers to a parameter is
//!   left without `_xlpm.`, and no word is read as a defined name;
//! - `prepare` of the text `prepare` returned gives the same `Prepared`, for
//!   every formula the properties above generate.

use super::super::prepare;
use proptest::prelude::*;
use xlsx_graft_compat::{Feature, Known, Prefix, functions, look_up};
use xlsx_graft_formula::{analyze, unprefixed_params};

/// The names of the table's functions that have a prefix to write (features
/// and functions with an unknown prefix left out), and a few that have no
/// row.
fn names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = functions()
        .iter()
        .map(|row| row.name)
        .filter(|name| !Feature::ALL.iter().any(|f| f.as_str() == *name))
        .collect();
    names.extend(["SUM", "IF", "ABS", "ANCHORARRAY", "SINGLE"]);
    names.retain(|name| prefix_of(name).is_some());
    names
}

/// The prefix the table gives `name`, `None` when it says none.
fn prefix_of(name: &str) -> Option<&'static str> {
    match look_up(name).known {
        Known::Versioned { row, .. } => row.prefix.as_str(),
        Known::Baseline { baseline, .. } => baseline.prefix.as_str(),
        _ => None,
    }
}

/// `text` with the letter case each bit of `seed` says: upper case for a 1.
fn cased(text: &str, seed: u64) -> String {
    text.chars()
        .enumerate()
        .map(|(at, c)| {
            if seed >> (at % 64) & 1 == 1 {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect()
}

const WRITTEN_PREFIXES: [&str; 4] = ["", "_xlfn.", "_xlws.", "_xlfn._xlws."];

/// Pieces of a formula that name no function of the table.
const PLAIN: &[&str] = &[
    "foo",
    "bar_1",
    "3.5",
    "A1",
    "B2:C3",
    "$D$4",
    "Sheet1!A1",
    "'my sheet'!B2",
    "\"text(\"",
    "TRUE",
    "MYFUNC(1)",
    "_xludf.Thing(2)",
    "日本語",
    "é",
    "\"_x0041_\"",
    "T[a]",
    "{1,2;3,4}",
];

const OPERATORS: &[&str] = &["+", "-", "*", "/", "&", "^", ">=", "<>", "<", ",", " ", "="];

proptest! {
    #[test]
    fn a_call_has_the_tables_prefix_in_the_prepared_text_and_is_read_back_as_the_same_function(
        calls in proptest::collection::vec(
            (any::<proptest::sample::Index>(), 0..4_usize, any::<u64>()),
            1..8,
        ),
    ) {
        let names = names();
        let formula = calls
            .iter()
            .map(|(name, prefix, seed)| {
                let written = format!("{}{}", WRITTEN_PREFIXES[*prefix], names[name.index(names.len())]);
                format!("{}(1)", cased(&written, *seed))
            })
            .collect::<Vec<_>>()
            .join("+");
        let prepared = prepare(&formula).unwrap();
        assert_idempotent(&formula)?;
        let before = analyze(&formula);
        let after = analyze(&prepared.text);
        prop_assert_eq!(after.facts.calls.len(), before.facts.calls.len());
        for (read, written) in after.facts.calls.iter().zip(&before.facts.calls) {
            prop_assert_eq!(&read.name, &written.name);
            prop_assert_eq!(Some(read.prefix.as_str()), prefix_of(&read.name), "{}", prepared.text);
        }
    }

    #[test]
    fn a_formula_with_no_function_of_the_table_is_returned_unchanged(
        pieces in proptest::collection::vec(
            (proptest::sample::select(PLAIN), proptest::sample::select(OPERATORS)),
            1..8,
        ),
    ) {
        let mut formula = String::new();
        for (at, (piece, operator)) in pieces.iter().enumerate() {
            if at > 0 {
                formula.push_str(operator);
            }
            formula.push_str(piece);
        }
        let prepared = prepare(&formula).unwrap();
        assert_idempotent(&formula)?;
        prop_assert_eq!(prepared.text, formula);
        prop_assert!(!prepared.spills);
    }

    #[test]
    fn the_parameters_of_a_let_or_lambda_are_read_back_as_parameters(
        names in proptest::sample::subsequence(PARAMETERS, 1..=4),
        lambda in any::<bool>(),
    ) {
        let formula = let_or_lambda(&names, lambda);
        let prepared = prepare(&formula).unwrap();
        assert_idempotent(&formula)?;
        let read = analyze(&prepared.text);
        let mut params: Vec<&str> = read.facts.params.iter().map(|p| p.name.as_str()).collect();
        params.sort_unstable();
        params.dedup();
        let mut expected: Vec<String> = names.iter().map(|name| name.to_ascii_uppercase()).collect();
        expected.sort_unstable();
        prop_assert_eq!(params, expected, "{}", prepared.text);
        prop_assert!(unprefixed_params(&read).is_empty(), "{}", prepared.text);
        let named: Vec<&str> = read.facts.names.iter().map(|n| n.name.as_str()).collect();
        prop_assert!(named.is_empty(), "{}: {:?}", prepared.text, named);
    }
}

/// Names for the parameters of a LET or LAMBDA: none is a cell reference or
/// a function of the table.
const PARAMETERS: &[&str] = &["x", "y", "acc", "f", "total"];

/// A LET (or a LAMBDA) that defines each of `names` and uses each in its
/// calculation (`LET(x,1,y,x+1,x+y)`, `LAMBDA(x,y,x+y)`), written with no
/// `_xlpm.` and no `_xlfn.`.
fn let_or_lambda(names: &[&str], lambda: bool) -> String {
    let sum = names.join("+");
    if lambda {
        return format!("LAMBDA({},{sum})", names.join(","));
    }
    let mut out = String::from("LET(");
    for (at, name) in names.iter().enumerate() {
        let value = if at == 0 {
            "1".to_owned()
        } else {
            format!("{}+1", names[at - 1])
        };
        out.push_str(&format!("{name},{value},"));
    }
    out.push_str(&sum);
    out.push(')');
    out
}

/// `prepare` of the text `prepare` returned gives the same `Prepared`.
fn assert_idempotent(formula: &str) -> Result<(), TestCaseError> {
    let once = prepare(formula).unwrap();
    prop_assert_eq!(prepare(&once.text), Ok(once));
    Ok(())
}

#[test]
fn the_names_the_property_draws_from_are_many_and_have_every_prefix() {
    let names = names();
    assert!(names.len() > 100);
    for prefix in [Prefix::Bare, Prefix::Xlfn, Prefix::XlfnXlws] {
        assert!(names.iter().any(|name| prefix_of(name) == prefix.as_str()));
    }
}
