//! `set_defined_name` and `remove_defined_name`: replace or append, the
//! spelling a name is written with, and each error with the state left as
//! it was.

use super::{NS, TABLE, defined, fingerprint, names_of, open, package};
use crate::WriteLimits;
use crate::sheet::CellRange;
use crate::structure::edit::StructureEdit;
use crate::structure::edit::state::{NameEntry, Scope, Text};
use crate::structure::{DefinedNameFault, SheetNameFault, StructureError};
use xlsx_graft_diagnostics::Diagnostics;

#[test]
fn a_name_is_appended_or_replaces_the_one_of_the_same_name_in_its_scope() {
    let names = defined(&[
        ("Total", "", "A!$A$1"),
        ("Total", "1", "B!$A$1"),
        ("Other", "", "A!$B$1"),
    ]);
    let mut edit = open(&["A", "B"], &names);
    edit.set_defined_name("total", None, "A!$C$3").unwrap();
    edit.set_defined_name("Total", Some("b"), "B!$D$4").unwrap();
    edit.set_defined_name("New", Some("A"), "A!$E$5").unwrap();
    edit.set_defined_name("Same", None, "1").unwrap();
    assert_eq!(
        names_of(&edit),
        [
            ("total".into(), Scope::Book, "A!$C$3".into()),
            ("Total".into(), Scope::Sheet(1), "B!$D$4".into()),
            ("Other".into(), Scope::Book, "A!$B$1".into()),
            ("New".into(), Scope::Sheet(0), "A!$E$5".into()),
            ("Same".into(), Scope::Book, "1".into()),
        ]
    );
    let entries = &edit.state.names;
    // The replaced name keeps the definedName it came from, and says its
    // spelling changed only when it did.
    assert_eq!(
        entries.iter().map(|entry| entry.origin).collect::<Vec<_>>(),
        [Some(0), Some(1), Some(2), None, None]
    );
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.name_changed)
            .collect::<Vec<_>>(),
        [true, false, false, false, false]
    );
}

#[test]
fn a_built_in_name_is_written_with_its_own_spelling_whatever_letters_it_came_in() {
    let mut edit = open(&["A"], "");
    edit.set_defined_name("_XLNM.print_area", Some("A"), "A!$A$1:$B$2")
        .unwrap();
    edit.set_defined_name("_xlnm.PRINT_AREA", Some("A"), "A!$A$1:$C$3")
        .unwrap();
    assert_eq!(
        names_of(&edit),
        [(
            "_xlnm.Print_Area".into(),
            Scope::Sheet(0),
            "A!$A$1:$C$3".into()
        )]
    );
    // An original name written in other letters is the same name.
    let names = defined(&[("_xlnm.print_area", "0", "A!$A$1")]);
    let mut edit = open(&["A"], &names);
    edit.set_defined_name("_xlnm.Print_Area", Some("A"), "A!$B$2")
        .unwrap();
    assert_eq!(edit.state.names.len(), 1);
    assert_eq!(edit.state.names[0].written, "_xlnm.Print_Area");
    assert!(edit.state.names[0].name_changed);
}

#[test]
fn a_name_is_written_with_its_xhhhh_escapes_made() {
    let mut edit = open(&["A"], "");
    edit.set_defined_name("a_x0041_b", None, "\"_x0041_\"")
        .unwrap();
    let (written, _, text) = names_of(&edit).remove(0);
    assert_eq!(written, "a_x005F_x0041_b");
    // The text is stored as the caller gave it, its escapes not made.
    assert_eq!(text, "\"_x0041_\"");
    edit.remove_defined_name("a_x0041_b", None).unwrap();
    assert!(names_of(&edit).is_empty());
}

#[test]
fn a_name_written_with_escapes_is_found_by_the_name_the_escapes_stand_for() {
    let names = defined(&[
        ("R_x0061_te", "", "1"),
        // `_x005F_` is an escaped `_`: the name is `a_x0041_b`.
        ("a_x005F_x0041_b", "", "2"),
        // The name is `aAb`.
        ("a_x0041_b", "", "3"),
        ("_x005F_xlnm.Print_Area", "0", "A!$A$1"),
        // Two escapes are the one character U+1F600.
        ("a_xD83D__xDE00_", "", "5"),
        ("Ke_x0065_p", "", "4"),
        // The workbook has no sheet at position 9: no call changes it.
        ("R_x0061_te", "9", "6"),
    ]);
    let mut edit = open(&["A"], &names);
    edit.set_defined_name("RATE", None, "10").unwrap();
    edit.set_defined_name("a_x0041_b", None, "20").unwrap();
    edit.set_defined_name("aab", None, "30").unwrap();
    edit.set_defined_name("_xlnm.print_area", Some("A"), "A!$B$2")
        .unwrap();
    edit.set_defined_name("a😀", None, "50").unwrap();
    assert_eq!(
        names_of(&edit),
        [
            ("RATE".into(), Scope::Book, "10".into()),
            ("a_x005F_x0041_b".into(), Scope::Book, "20".into()),
            ("aab".into(), Scope::Book, "30".into()),
            ("_xlnm.Print_Area".into(), Scope::Sheet(0), "A!$B$2".into()),
            ("a😀".into(), Scope::Book, "50".into()),
            ("Ke_x0065_p".into(), Scope::Book, "4".into()),
            ("R_x0061_te".into(), Scope::Raw(9), "6".into()),
        ]
    );
}

#[test]
fn of_several_definitions_of_a_name_the_last_is_replaced_and_all_are_removed() {
    let names = defined(&[
        ("Total", "", "1"),
        ("T_x006F_tal", "", "2"),
        ("Total", "0", "3"),
        ("TOTAL", "", "4"),
        ("Other", "", "5"),
    ]);
    let mut edit = open(&["A"], &names);
    edit.set_defined_name("Total", None, "9").unwrap();
    assert_eq!(
        names_of(&edit),
        [
            ("Total".into(), Scope::Book, "1".into()),
            ("T_x006F_tal".into(), Scope::Book, "2".into()),
            ("Total".into(), Scope::Sheet(0), "3".into()),
            ("Total".into(), Scope::Book, "9".into()),
            ("Other".into(), Scope::Book, "5".into()),
        ]
    );
    edit.remove_defined_name("Total", None).unwrap();
    assert_eq!(
        names_of(&edit),
        [
            ("Total".into(), Scope::Sheet(0), "3".into()),
            ("Other".into(), Scope::Book, "5".into()),
        ]
    );
    assert_eq!(
        edit.state.removed_names.iter().copied().collect::<Vec<_>>(),
        [0, 1, 3]
    );
}

#[test]
fn a_name_a_table_has_is_refused_when_the_table_writes_it_with_an_escape() {
    let table = format!(r#"<table xmlns="{NS}" name="T_x0062_l" displayName="Sh_x006F_w"/>"#);
    let package = &mut package(
        "",
        &[("A", "")],
        "",
        &[("xl/tables/table1.xml", TABLE, &table)],
    );
    let mut diagnostics = Diagnostics::new();
    let mut edit = StructureEdit::open(package, &WriteLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    for (name, table) in [("tbl", "Tbl"), ("show", "Show")] {
        assert_eq!(
            edit.set_defined_name(name, None, "1"),
            Err(StructureError::DefinedNameTable {
                name: name.into(),
                table: table.into()
            })
        );
    }
}

#[test]
fn a_set_that_fails_changes_nothing() {
    let package = &mut package(
        "",
        &[("A", "")],
        "",
        &[(
            "xl/tables/table1.xml",
            TABLE,
            &format!(r#"<table xmlns="{NS}" name="Tbl" displayName="Show"/>"#),
        )],
    );
    let mut diagnostics = Diagnostics::new();
    let mut edit = StructureEdit::open(package, &WriteLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let before = fingerprint(&edit);
    let invalid = StructureError::DefinedNameInvalid {
        name: "1a".into(),
        reason: DefinedNameFault::Character,
    };
    assert_eq!(edit.set_defined_name("1a", None, "1"), Err(invalid));
    assert_eq!(
        edit.set_defined_name("show", None, "1"),
        Err(StructureError::DefinedNameTable {
            name: "show".into(),
            table: "Show".into()
        })
    );
    assert_eq!(
        edit.set_defined_name("TBL", Some("A"), "1"),
        Err(StructureError::DefinedNameTable {
            name: "TBL".into(),
            table: "Tbl".into()
        })
    );
    assert_eq!(
        edit.set_defined_name("N", Some("Z"), "1"),
        Err(StructureError::SheetMissing { name: "Z".into() })
    );
    assert_eq!(
        edit.set_defined_name("N", None, "\"abc"),
        Err(StructureError::FormulaMalformed {
            formula: "\"abc".into()
        })
    );
    assert_eq!(
        edit.set_defined_name("N", None, "A!A1+Z!A1"),
        Err(StructureError::FormulaSheetMissing {
            formula: "A!A1+Z!A1".into(),
            sheet: "Z".into()
        })
    );
    assert_eq!(
        edit.set_defined_name("N", None, "SUM(A:Y!A1)"),
        Err(StructureError::FormulaSheetMissing {
            formula: "SUM(A:Y!A1)".into(),
            sheet: "Y".into()
        })
    );
    assert_eq!(fingerprint(&edit), before);
}

#[test]
fn a_formula_may_name_a_sheet_in_any_letter_case_or_a_book_that_is_not_this_one() {
    let mut edit = open(&["Data"], "");
    edit.set_defined_name("N", None, "'data'!A1+DATA!A2+[1]Other!A1")
        .unwrap();
    assert_eq!(names_of(&edit).len(), 1);
}

#[test]
fn the_name_that_would_be_the_65537th_is_refused_and_a_replacement_is_not() {
    let names = defined(&[("First", "", "1")]);
    let mut edit = open(&["A"], &names);
    let entry = || NameEntry {
        written: "Filler".into(),
        folded: "filler".into(),
        scope: Scope::Book,
        text: Text::Changed("1".into()),
        origin: None,
        name_changed: false,
        hidden: false,
        unresolved: None,
    };
    edit.state.names.extend((1..65_536).map(|_| entry()));
    assert_eq!(edit.state.names.len(), 65_536);
    let before = fingerprint(&edit);
    assert_eq!(
        edit.set_defined_name("Last", None, "1"),
        Err(StructureError::DefinedNamesTooMany)
    );
    assert_eq!(fingerprint(&edit), before);
    edit.set_defined_name("first", None, "2").unwrap();
    assert_eq!(edit.state.names.len(), 65_536);
}

#[test]
fn a_name_is_removed_by_its_name_and_scope_letter_case_aside() {
    let names = defined(&[
        ("Total", "", "A!$A$1"),
        ("Total", "1", "B!$A$1"),
        ("Keep", "", "1"),
    ]);
    let mut edit = open(&["A", "B"], &names);
    edit.remove_defined_name("TOTAL", Some("b")).unwrap();
    assert_eq!(
        edit.state.removed_names.iter().copied().collect::<Vec<_>>(),
        [1]
    );
    edit.remove_defined_name("total", None).unwrap();
    assert_eq!(
        edit.state.removed_names.iter().copied().collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(names_of(&edit).len(), 1);
    // A name this edit added leaves no original name to remove.
    edit.set_defined_name("Fresh", None, "1").unwrap();
    edit.remove_defined_name("fresh", None).unwrap();
    assert_eq!(edit.state.removed_names.len(), 2);
    assert_eq!(names_of(&edit).len(), 1);
}

#[test]
fn a_remove_that_fails_changes_nothing() {
    let names = defined(&[("Total", "", "A!$A$1"), ("Raw", "9", "1")]);
    let mut edit = open(&["A"], &names);
    let before = fingerprint(&edit);
    assert_eq!(
        edit.remove_defined_name("Total", Some("Z")),
        Err(StructureError::SheetMissing { name: "Z".into() })
    );
    assert_eq!(
        edit.remove_defined_name("Total", Some("A")),
        Err(StructureError::DefinedNameMissing {
            name: "Total".into()
        })
    );
    assert_eq!(
        edit.remove_defined_name("Nope", None),
        Err(StructureError::DefinedNameMissing {
            name: "Nope".into()
        })
    );
    // A name of a sheet number the workbook does not have is in no scope a
    // caller can name.
    assert_eq!(
        edit.remove_defined_name("Raw", None),
        Err(StructureError::DefinedNameMissing { name: "Raw".into() })
    );
    assert_eq!(fingerprint(&edit), before);
}

#[test]
fn a_local_sheet_id_equal_to_the_number_of_sheets_is_kept_as_a_raw_scope() {
    let names = defined(&[("Last", "1", "1"), ("Past", "2", "1")]);
    let edit = open(&["A", "B"], &names);
    let scopes: Vec<Scope> = names_of(&edit)
        .into_iter()
        .map(|(_, scope, _)| scope)
        .collect();
    assert_eq!(scopes, [Scope::Sheet(1), Scope::Raw(2)]);
}

#[test]
fn an_empty_formula_is_malformed() {
    let mut edit = open(&["A"], "");
    let before = fingerprint(&edit);
    for formula in ["", "  ", "\t\n", "\u{3000}"] {
        assert_eq!(
            edit.set_defined_name("N", None, formula),
            Err(StructureError::FormulaMalformed {
                formula: formula.into()
            })
        );
    }
    assert_eq!(fingerprint(&edit), before);
}

#[test]
fn a_formula_with_a_leading_equals_sign_is_refused_before_it_is_read() {
    let mut edit = open(&["A"], "");
    let before = fingerprint(&edit);
    for formula in ["=A!$A$1", " =1", "=", "=\"a", "=No!A1"] {
        let error = StructureError::FormulaLeadingEquals {
            formula: formula.into(),
        };
        assert_eq!(
            error.to_string(),
            format!(
                "the formula {formula:?} starts with '=', which a workbook does not store: \
                 write it without the '='"
            )
        );
        assert_eq!(edit.set_defined_name("N", None, formula), Err(error));
    }
    assert_eq!(fingerprint(&edit), before);
    // An `=` that is not the first character is an operator.
    edit.set_defined_name("N", None, "A!$A$1=1").unwrap();
    assert_eq!(names_of(&edit).len(), 1);
}

/// The names of the edit, each with whether it is written hidden.
fn hidden(edit: &StructureEdit<'_>) -> Vec<(String, Scope, String, bool)> {
    (names_of(edit).into_iter().zip(&edit.state.names))
        .map(|((name, scope, text), entry)| (name, scope, text, entry.hidden))
        .collect()
}

#[test]
fn the_name_of_an_auto_filter_is_the_sheets_hidden_filter_database() {
    let range = |text| Some(CellRange::parse(text).unwrap());
    let names = defined(&[
        ("_XLNM._filterdatabase", "0", "A!$A$1:$B$2"),
        ("Total", "", "1"),
    ]);
    let mut edit = open(&["A", "It's"], &names);
    edit.set_auto_filter("a", range("A1:D10")).unwrap();
    edit.set_auto_filter("IT'S", range("AA3:XFD1048576"))
        .unwrap();
    let name = || "_xlnm._FilterDatabase".to_owned();
    assert_eq!(
        hidden(&edit),
        [
            (name(), Scope::Sheet(0), "'A'!$A$1:$D$10".into(), true),
            ("Total".into(), Scope::Book, "1".into(), false),
            (
                name(),
                Scope::Sheet(1),
                "'It''s'!$AA$3:$XFD$1048576".into(),
                true
            ),
        ]
    );
    edit.set_auto_filter("A", None).unwrap();
    let left = hidden(&edit);
    assert_eq!(left.len(), 2);
    // The sheet has no such name now, so removing it again changes nothing.
    edit.set_auto_filter("A", None).unwrap();
    assert_eq!(hidden(&edit), left);
    let missing = Err(StructureError::SheetMissing {
        name: "Nope".into(),
    });
    assert_eq!(edit.set_auto_filter("Nope", None), missing);
    assert_eq!(edit.set_auto_filter("Nope", range("A1:B2")), missing);
    assert_eq!(hidden(&edit), left);
}

#[test]
fn a_filter_database_set_by_its_name_is_hidden_and_no_other_name_is() {
    let mut edit = open(&["A"], "");
    edit.set_defined_name("_xlnm._filterdatabase", Some("A"), "A!$A$1:$B$2")
        .unwrap();
    edit.set_defined_name("_xlnm.Print_Area", Some("A"), "A!$A$1")
        .unwrap();
    edit.set_defined_name("FilterDatabase", None, "1").unwrap();
    let flags: Vec<bool> = edit.state.names.iter().map(|entry| entry.hidden).collect();
    assert_eq!(flags, [true, false, false]);
}

#[test]
fn an_auto_filter_on_a_sheet_whose_name_a_formula_cannot_hold_is_refused_and_changes_nothing() {
    let range = || Some(CellRange::parse("A1:B2").unwrap());
    let long = format!("{}?", "a".repeat(31));
    let names = [
        "A:B", "A[1]", "[1]S", "a/b*?", "[x", "x]", "a*", "a?", "a/", "a\\", &long,
    ];
    for name in names {
        let mut edit = open(&[name], &defined(&[("Total", "", "1")]));
        let before = fingerprint(&edit);
        assert_eq!(
            edit.set_auto_filter(&name.to_lowercase(), range()),
            Err(StructureError::SheetNameInvalid {
                name: name.into(),
                reason: SheetNameFault::Character,
            })
        );
        assert_eq!(edit.set_auto_filter(name, None), Ok(()), "{name}");
        assert_eq!(fingerprint(&edit), before, "{name}");
    }
}

#[test]
fn an_auto_filter_on_a_sheet_whose_name_breaks_only_another_rule_is_set() {
    let long = "a".repeat(32);
    for (name, formula) in [
        (&*long, format!("{long}!$A$1:$B$2")),
        ("history", "history!$A$1:$B$2".into()),
        ("'", "''''!$A$1:$B$2".into()),
        ("a&#9;b", "'a\tb'!$A$1:$B$2".into()),
        ("_x0001_", "'\u{1}'!$A$1:$B$2".into()),
        ("", "''!$A$1:$B$2".into()),
    ] {
        let mut edit = open(&[name], "");
        let sheet = super::sheet_names(&edit).remove(0);
        let range = CellRange::parse("A1:B2").unwrap();
        let set = edit.set_auto_filter(&sheet, Some(range));
        assert_eq!(set, Ok(()), "{name}");
        let expected = ("_xlnm._FilterDatabase".into(), Scope::Sheet(0), formula);
        assert_eq!(names_of(&edit), [expected]);
    }
}

#[test]
fn an_auto_filter_is_refused_when_a_table_has_the_name_of_its_defined_name() {
    let table = format!(r#"<table xmlns="{NS}" name="T" displayName="_XLNM._FilterDatabase"/>"#);
    let package = &mut package(
        "",
        &[("A", "")],
        "",
        &[("xl/tables/table1.xml", TABLE, &table)],
    );
    let mut diagnostics = Diagnostics::new();
    let mut edit = StructureEdit::open(package, &WriteLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let before = fingerprint(&edit);
    assert_eq!(
        edit.set_auto_filter("A", Some(CellRange::parse("A1:B2").unwrap())),
        Err(StructureError::DefinedNameTable {
            name: "_xlnm._FilterDatabase".into(),
            table: "_XLNM._FilterDatabase".into(),
        })
    );
    assert_eq!(edit.set_auto_filter("A", None), Ok(()));
    assert_eq!(fingerprint(&edit), before);
}
