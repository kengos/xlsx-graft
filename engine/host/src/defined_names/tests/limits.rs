//! The limits of the list: 10,000 names, 1,000,000 characters of formulas
//! returned and 1,000,000 characters of sheet names returned as scopes, each
//! at the bound and past it.

use super::{defined, to_json, view_of, workbook};
use crate::defined_names::NameText;
use crate::policy::limits::HostLimits;
use serde_json::Value;

/// How many names the view of the sheet `sheet` and `names` lists, and its
/// `truncated`.
fn counted(sheet: &str, names: &str) -> (usize, Value) {
    let bytes = workbook(&[sheet], names);
    let view = view_of(bytes, None, NameText::Exact, &HostLimits::default());
    let value = to_json(&view);
    let count = value["definedNames"].as_array().unwrap().len();
    (count, value["truncated"].clone())
}

#[test]
fn ten_thousand_names_are_listed_and_the_next_is_left_out() {
    let names = |count: usize| defined("A", "1").repeat(count);
    assert_eq!(counted("Data", &names(10_000)), (10_000, false.into()));
    assert_eq!(counted("Data", &names(10_001)), (10_000, true.into()));
}

#[test]
fn a_million_characters_of_formulas_are_returned_and_no_more() {
    // 125 formulas of 8,000 characters are 1,000,000 characters. A formula
    // that is not returned is not counted.
    // `é` is one character of two bytes.
    for c in ["1", "é"] {
        let full = [
            defined("Long", &c.repeat(8_193)),
            defined("Unsafe", &format!("{}_x202E_", c.repeat(8_000))),
            defined("A", &c.repeat(8_000)).repeat(125),
        ]
        .concat();
        assert_eq!(counted("Data", &full), (127, false.into()), "{c}");
        let over = [full, defined("B", "1"), defined("C", "")].concat();
        assert_eq!(counted("Data", &over), (127, true.into()), "{c}");
    }
}

#[test]
fn a_million_characters_of_scopes_are_returned_and_no_more() {
    let names =
        |count: usize| r#"<definedName name="A" localSheetId="0">1</definedName>"#.repeat(count);
    // U+1F600 is one character of four bytes and two UTF-16 code units.
    for c in ["s", "\u{1f600}"] {
        let sheet = c.repeat(1_000);
        assert_eq!(counted(&sheet, &names(1_000)), (1_000, false.into()), "{c}");
        assert_eq!(counted(&sheet, &names(1_001)), (1_000, true.into()), "{c}");
    }
}
