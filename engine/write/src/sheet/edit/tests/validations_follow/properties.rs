//! Properties of the formula of a rule that follows the renames and deletes
//! of a structure edit, for generated formulas and renames and deletes:
//!
//! - after renames alone, the formula names the sheets it was built to name,
//!   each renamed one with its new name;
//! - after a delete, no sheet name of it is the sheet deleted, the others are
//!   some of those it named, in their order, and nothing of a reference is
//!   left after a `#REF!`. Where no `:` joins two parts and no call has a
//!   sheet name in front, exactly the others are left.

use super::{new_sheet, push};
use crate::sheet::{DataValidation, Sqref, ValidationKind, ValidationRule};
use crate::tests::rule_formulas::generated;
use proptest::prelude::*;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_formula::analyze;

use super::super::r;

/// Names a sheet is renamed to.
const NEW_NAMES: &[&str] = &[
    "Delta", "My Sheet", "E5x", "A1", "TRUE", "日本", "O'Brien", "_xlfn.X",
];

/// A rename or a delete of one of the sheets there are then.
#[derive(Debug, Clone)]
struct Change {
    sheet: prop::sample::Index,
    /// The new name; `None` deletes the sheet.
    new: Option<&'static str>,
}

fn change() -> impl Strategy<Value = Change> {
    let new = proptest::option::weighted(0.6, proptest::sample::select(NEW_NAMES));
    (any::<prop::sample::Index>(), new).prop_map(|(sheet, new)| Change { sheet, new })
}

/// The custom rule of `formula` on the sheet `Alpha`, when it is taken.
fn custom(formula: &str) -> Option<DataValidation> {
    let stated = ValidationRule {
        sqref: Sqref::from(r("A1")),
        kind: ValidationKind::Custom(formula.to_owned()),
        allow_blank: false,
        prompt: None,
        alert: None,
    };
    DataValidation::new(&stated, "Alpha", DateSystem::Base1900).ok()
}

/// The text of the one `xm:f` of `xml`.
fn written(xml: &str) -> String {
    let (_, after) = xml.split_once("<xm:f>").unwrap();
    let (text, _) = after.split_once("</xm:f>").unwrap();
    (text.replace("&lt;", "<").replace("&gt;", ">")).replace("&amp;", "&")
}

/// Whether `left` are some of `all`, in their order.
fn some_of(left: &[String], all: &[String]) -> bool {
    let mut all = all.iter();
    left.iter().all(|one| all.any(|other| other == one))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn a_rule_follows_renames_and_deletes(
        formula in generated(),
        changes in proptest::collection::vec(change(), 1..3),
    ) {
        let (text, mut expected) = formula.render("Alpha");
        // A rule that names no sheet follows nothing.
        let Some(rule) = custom(&text).filter(|_| formula.names_sheet()) else {
            return Ok(());
        };
        let mut gone = Vec::new();
        let got = new_sheet(|structure, writer| {
            push(structure, writer, rule, 1);
            let mut sheets = vec!["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()];
            for change in &changes {
                let at = change.sheet.index(sheets.len());
                let old = sheets[at].clone();
                let named = |name: &str| name.to_lowercase() == old.to_lowercase();
                match change.new {
                    Some(new) => {
                        let taken = sheets.iter().any(|one| one.to_lowercase() == new.to_lowercase());
                        if taken {
                            continue;
                        }
                        structure.rename_sheet(&old, new).unwrap();
                        for name in expected.iter_mut().filter(|name| named(name)) {
                            new.clone_into(name);
                        }
                        gone.retain(|name: &String| name.to_lowercase() != new.to_lowercase());
                        sheets[at] = new.to_owned();
                    }
                    None if sheets.len() > 1 => {
                        structure.delete_sheet(&old).unwrap();
                        expected.retain(|name| !named(name));
                        sheets.remove(at);
                        gone.push(old);
                    }
                    None => {}
                }
            }
        });
        let after = written(&got.unwrap());
        let named: Vec<String> = (analyze(&after).facts.sheet_prefixes.into_iter())
            .map(|prefix| match prefix.last {
                Some(last) => format!("{}..{last}", prefix.first),
                None => prefix.first,
            })
            .collect();
        // A delete removes exactly the names of the sheet deleted where no
        // `:` and no call can put another reference inside what is deleted.
        if gone.is_empty() || formula.deletes_one_name_at_a_time() {
            prop_assert_eq!(&named, &expected, "{} -> {} {:?}", text, after, changes);
        } else {
            prop_assert!(some_of(&named, &expected), "{} -> {} {:?}", text, after, changes);
        }
        for name in &gone {
            let lower = after.to_lowercase();
            let name = name.to_lowercase();
            prop_assert!(!named.iter().any(|one| one.to_lowercase() == name), "{} -> {}", text, after);
            for start in [format!("{name}!"), format!("'{}'!", name.replace('\'', "''"))] {
                let found = lower.match_indices(&start).any(|(at, _)| {
                    !lower[..at].chars().next_back().is_some_and(char::is_alphanumeric)
                });
                prop_assert!(!found, "{} -> {} {:?}", text, after, changes);
            }
        }
        // Nothing of a reference is left after a `#REF!`. Where two values are
        // written with no operator between them (`#REF!'Beta'!A1`), the next
        // value may follow one instead, at no more places than that.
        let prefixes: Vec<usize> = (analyze(&after).facts.sheet_prefixes.iter())
            .map(|prefix| prefix.span.start)
            .collect();
        let mut followed = 0;
        for (at, found) in after.match_indices("#REF!") {
            let at = at + found.len();
            let rest = &after[at..];
            if rest.chars().next().is_none_or(|next| "+,&): %".contains(next)) {
                continue;
            }
            let value = prefixes.contains(&at) || rest.starts_with("#REF!");
            prop_assert!(value, "{} -> {}", text, after);
            followed += 1;
        }
        prop_assert!(followed <= formula.touching(), "{} -> {}", text, after);
    }
}
