//! `set_filter_name`: the formula of the range, the name set, replaced and
//! removed in the scope of its sheet, `hidden` in the workbook part written,
//! and each error with the state left as it was.

use super::{TABLE, applied, defined, fingerprint, names_of, open, open_zip, package, zip};
use crate::WriteLimits;
use crate::sheet::CellRange;
use crate::structure::edit::StructureEdit;
use crate::structure::edit::state::{NameEntry, Scope, Text};
use crate::structure::{SheetNameFault, StructureError};
use xlsx_graft_diagnostics::Diagnostics;

const NAME: &str = "_xlnm._FilterDatabase";

fn range(text: &str) -> Option<CellRange> {
    Some(CellRange::parse(text).unwrap())
}

/// The `definedNames` element written after `act` changed the workbook of the
/// sheets `A` and `B` with the `definedNames` element `names`.
fn written(names: &str, act: impl FnOnce(&mut StructureEdit<'_>)) -> String {
    let output = applied(package("", &[("A", ""), ("B", "")], names, &[]), act);
    let part = output.part("/xl/workbook.xml").unwrap();
    let (_, rest) = part.split_once("</sheets>").unwrap();
    rest.strip_suffix("</workbook>").unwrap().to_owned()
}

#[test]
fn the_formula_is_the_absolute_range_on_the_sheet_quoted_as_a_formula_quotes_it() {
    let mut edit = open(&["Report", "It's 1", "A1"], "");
    edit.set_filter_name("report", range("D10:A1")).unwrap();
    edit.set_filter_name("IT'S 1", range("AA2:XFD1048576"))
        .unwrap();
    edit.set_filter_name("a1", range("B2:B3")).unwrap();
    assert_eq!(
        names_of(&edit),
        [
            (NAME.into(), Scope::Sheet(0), "Report!$A$1:$D$10".into()),
            (
                NAME.into(),
                Scope::Sheet(1),
                "'It''s 1'!$AA$2:$XFD$1048576".into()
            ),
            (NAME.into(), Scope::Sheet(2), "'A1'!$B$2:$B$3".into()),
        ]
    );
}

#[test]
fn a_name_added_is_hidden_and_one_replaced_is_made_hidden_and_keeps_its_other_attributes() {
    let set = |edit: &mut StructureEdit<'_>| {
        edit.set_filter_name("A", range("A1:B2")).unwrap();
    };
    let expected = format!(
        r#"<definedNames><definedName name="{NAME}" localSheetId="0" hidden="1">'A'!$A$1:$B$2</definedName></definedNames>"#
    );
    assert_eq!(written("", set), expected);
    for (before, after) in [
        (r#" comment="c""#, r#" comment="c" hidden="1""#),
        (r#" hidden="0" comment="c""#, r#" hidden="1" comment="c""#),
    ] {
        let name = |attributes: &str, text: &str| {
            format!(
                r#"<definedNames><definedName name="{NAME}" localSheetId="0"{attributes}>{text}</definedName></definedNames>"#
            )
        };
        assert_eq!(
            written(&name(before, "A!$C$1:$D$9"), set),
            name(after, "'A'!$A$1:$B$2")
        );
    }
}

#[test]
fn set_defined_name_writes_only_the_name_of_a_filter_hidden() {
    let names = r#"<definedNames><definedName name="Seen" hidden="1">1</definedName><definedName name="Other">2</definedName></definedNames>"#;
    let got = written(names, |edit| {
        edit.set_defined_name("Seen", None, "3").unwrap();
        edit.set_defined_name("Other", None, "4").unwrap();
        edit.set_defined_name("_xlnm.Print_Area", Some("B"), "B!$A$1")
            .unwrap();
        edit.set_defined_name("_XLNM._filterdatabase", Some("B"), "B!$A$1:$A$2")
            .unwrap();
    });
    assert_eq!(
        got,
        [
            r#"<definedNames><definedName name="Seen" hidden="1">3</definedName>"#,
            r#"<definedName name="Other">4</definedName>"#,
            r#"<definedName name="_xlnm.Print_Area" localSheetId="1">B!$A$1</definedName>"#,
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="1" hidden="1">B!$A$1:$A$2</definedName></definedNames>"#,
        ]
        .concat()
    );
}

#[test]
fn none_removes_the_name_of_the_sheet_alone_and_every_definition_of_it() {
    let names = defined(&[
        (NAME, "0", "A!$A$1:$B$2"),
        (NAME, "1", "B!$A$1:$B$2"),
        (NAME, "0", "A!$A$1:$B$9"),
    ]);
    let mut edit = open(&["A", "B"], &names);
    edit.set_filter_name("a", None).unwrap();
    assert_eq!(
        names_of(&edit),
        [(NAME.into(), Scope::Sheet(1), "B!$A$1:$B$2".into())]
    );
    // A sheet with no such name is left as it is.
    let before = fingerprint(&edit);
    edit.set_filter_name("A", None).unwrap();
    assert_eq!(fingerprint(&edit), before);
}

#[test]
fn a_call_that_is_refused_changes_nothing() {
    let mut edit = open(&["A"], &defined(&[(NAME, "0", "A!$A$1:$B$2")]));
    let missing = Err(StructureError::SheetMissing { name: "Z".into() });
    let before = fingerprint(&edit);
    assert_eq!(edit.set_filter_name("Z", range("A1:B2")), missing);
    assert_eq!(edit.set_filter_name("Z", None), missing);
    assert_eq!(fingerprint(&edit), before);
    // The name a sheet has is replaced when the workbook holds the most names
    // it can, and a name to add is refused.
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
    edit.set_filter_name("A", range("C1:D2")).unwrap();
    edit.set_filter_name("A", None).unwrap();
    edit.state.names.push(entry());
    let before = fingerprint(&edit);
    assert_eq!(
        edit.set_filter_name("A", range("C1:D2")),
        Err(StructureError::DefinedNamesTooMany)
    );
    assert_eq!(fingerprint(&edit), before);
}

#[test]
fn a_range_on_a_sheet_whose_name_a_formula_cannot_hold_is_refused_and_changes_nothing() {
    let long = format!("{}?", "a".repeat(31));
    for name in ["A:B", "a[b", "x]", "a*", "a?", "a/", "a\\", "'a:b", &long] {
        let mut edit = open(&[name], &defined(&[("Total", "", "1")]));
        let before = fingerprint(&edit);
        assert_eq!(
            edit.set_filter_name(&name.to_lowercase(), range("A1:B2")),
            Err(StructureError::SheetNameInvalid {
                name: name.into(),
                reason: SheetNameFault::Character,
            })
        );
        assert_eq!(edit.set_filter_name(name, None), Ok(()), "{name}");
        assert_eq!(fingerprint(&edit), before, "{name}");
    }
}

#[test]
fn a_range_is_refused_when_a_table_has_the_name_and_changes_nothing() {
    let table = r#"<table name="T" displayName="_XLNM._x005f_FilterDatabase"/>"#;
    let extra = [("xl/tables/table1.xml", TABLE, table)];
    let names = defined(&[(NAME, "0", "A!$A$1:$B$2")]);
    let mut package = open_zip(zip("", &[("A", ""), ("B", "")], &names, &extra));
    let limits = WriteLimits::default();
    let edit = StructureEdit::open(&mut package, &limits, &mut Diagnostics::new());
    let mut edit = edit.unwrap().unwrap();
    let before = fingerprint(&edit);
    for sheet in ["A", "B"] {
        assert_eq!(
            edit.set_filter_name(sheet, range("A1:B9")),
            Err(StructureError::DefinedNameTable {
                name: NAME.into(),
                table: "_XLNM._FilterDatabase".into(),
            })
        );
    }
    assert_eq!(fingerprint(&edit), before);
    assert_eq!(edit.set_filter_name("A", None), Ok(()));
    assert_eq!(names_of(&edit), []);
}
