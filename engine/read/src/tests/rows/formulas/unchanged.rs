//! Asking for formulas changes nothing else: the rows, their values and
//! the diagnostics are those of a reading that does not ask, as
//! `read_sheet` asserts for each sheet it reads.

use super::{ReadLimits, Row, collect, ignoring_worksheet, normal, read_sheet, row, worksheet};
use crate::tests::rows::{briefs, on_sheet};
use proptest::prelude::*;
use xlsx_graft_diagnostics::Limit;

#[test]
fn a_reading_that_does_not_ask_has_no_formulas() {
    let sheet = worksheet("<row><c><f>1</f><v>1</v></c></row>");
    let limits = ReadLimits::default();
    assert_eq!(
        collect(&sheet, None, &limits, &mut Row::new()),
        (vec![row(1, &["n:1"], &[])], vec![])
    );
}

#[test]
fn a_row_that_held_formulas_holds_none_in_a_reading_that_does_not_ask() {
    let sheet = worksheet("<row><c><f>1</f></c></row>");
    let limits = ReadLimits::default();
    let mut buffer = Row::new();
    let asked = collect(&sheet, Some(10), &limits, &mut buffer);
    assert_eq!(asked, (vec![row(1, &[""], &[normal("A1", "1")])], vec![]));
    assert_eq!(
        collect(&sheet, None, &limits, &mut buffer),
        (vec![row(1, &[""], &[])], vec![])
    );
}

#[test]
fn a_problem_stops_the_reading_as_when_formulas_are_not_asked_for() {
    for (rest, expected) in [
        ("<row><c><f>12", "xml_malformed"),
        (
            "<row><c><f>1</f><f>2</f></c></row></sheetData></worksheet>",
            "schema:UnexpectedElement:f",
        ),
        (
            "<row><c><v>1</v><f>2</f></c></row></sheetData></worksheet>",
            "schema:UnexpectedElement:f",
        ),
    ] {
        let whole = worksheet("<row><c><f>A</f></c></row>");
        let sheet = whole.replace("</sheetData></worksheet>", rest);
        let (rows, seen) = read_sheet(&sheet, 10, &ReadLimits::default());
        assert_eq!(
            (rows, briefs(&seen)),
            (
                vec![row(1, &[""], &[normal("A1", "A")])],
                vec![on_sheet(expected)]
            ),
            "{rest}"
        );
    }
}

/// What may stand inside an `f`: text, references, a CDATA section, a
/// comment, elements of the worksheet's namespace and elements of the
/// ignorable `o`.
const INSIDE: &[&str] = &[
    "1",
    "A1",
    " ",
    "&amp;",
    "<![CDATA[2]]>",
    "<!-- c -->",
    "_x0041_",
    "123456789",
    "<x/>",
    "<x>3</x>",
    "<o:x>4</o:x>",
    "<o:y/>",
];

/// The start tags of an `f`, with a `t`, an `si` and a `ref` that are valid,
/// and with ones that are not: an unknown `t`, a negative `si` and an empty
/// `ref`.
const F: &[&str] = &[
    "<f>",
    r#"<f t="shared" si="0">"#,
    r#"<f t="array" ref="A1:B2">"#,
    r#"<f t="dataTable" si="-1" ref="">"#,
    r#"<f t="x">"#,
];

/// The pieces of a `t="str"` cell, with or without an `f` and a `v`.
fn cell() -> impl Strategy<Value = Vec<&'static str>> {
    let inside = prop::collection::vec(prop::sample::select(INSIDE), 0..5);
    let f = prop_oneof![
        Just(vec!["<f/>"]),
        (prop::sample::select(F), inside).prop_map(|(start, inside)| [
            vec![start],
            inside,
            vec!["</f>"]
        ]
        .concat()),
    ];
    let v = prop::sample::select(&["<v>1</v>", "<v></v>", "<v>abcdefgh</v>"][..]);
    (prop::option::of(f), prop::option::of(v)).prop_map(|(f, v)| {
        let mut pieces = vec![r#"<c t="str">"#];
        pieces.extend(f.into_iter().flatten());
        pieces.extend(v);
        pieces.push("</c>");
        pieces
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn rows_of_random_formulas_read_the_same_but_for_the_formulas(
        first in cell(),
        more in prop::collection::vec((prop::bool::ANY, cell()), 0..4),
        // A piece put at a random place, which may break the sheet; an
        // empty one ends the part there.
        broken in prop::option::of((
            any::<prop::sample::Index>(),
            prop::sample::select(&["", "<f>", "</f>", "<c>", "</c>", "<v>", "x"][..]),
        )),
        max_formula in 0u64..16,
        max_row in 1u64..40,
    ) {
        let mut pieces = vec!["<row>"];
        pieces.extend(first);
        for (new_row, cell) in more {
            if new_row {
                pieces.extend(["</row>", "<row>"]);
            }
            pieces.extend(cell);
        }
        pieces.push("</row>");
        let mut cut = false;
        if let Some((at, piece)) = broken {
            // After the first `<row>` and `<c>`.
            let at = 2 + at.index(pieces.len() - 2);
            if piece.is_empty() {
                pieces.truncate(at);
                cut = true;
            } else {
                pieces.insert(at, piece);
            }
        }
        let mut sheet = ignoring_worksheet(&pieces.concat());
        if cut {
            sheet = sheet.replace("</sheetData></worksheet>", "");
        }
        let limits = ReadLimits {
            max_row_bytes: Limit::policy_of(max_row),
            ..ReadLimits::default()
        };
        // `read_sheet` asserts that the two readings agree.
        read_sheet(&sheet, max_formula, &limits);
    }
}
