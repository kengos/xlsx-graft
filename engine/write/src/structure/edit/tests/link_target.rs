//! `sheet_key`, `sheet_name`, `names_by_key`, `has_defined_name` and `link_location`: what a
//! link inside the workbook goes to, before and after the sheets change.

use super::open;
use crate::sheet::CellRange;
use crate::structure::{SheetNameFault, StructureError, link_location};

fn at(sheet: &str, range: &str) -> String {
    link_location(sheet, CellRange::parse(range).unwrap())
}

#[test]
fn a_key_names_the_same_sheet_after_a_rename_and_a_move_and_none_after_a_delete() {
    let mut edit = open(&["A", "B"], "");
    edit.add_sheet("New", Some(2), None).unwrap();
    let keys = ["a", "B", "NEW"].map(|name| edit.sheet_key(name).unwrap());
    let names = |edit: &crate::structure::StructureEdit<'_>| {
        let named = keys.map(|key| edit.sheet_name(key).map(str::to_owned));
        let by_key = edit.names_by_key();
        assert_eq!(by_key.len(), edit.sheet_names().count());
        let found = keys.map(|key| by_key.get(&key).map(|name| (*name).to_owned()));
        assert_eq!(found, named);
        named
    };
    let some = |names: [&str; 3]| names.map(|name| Some(name.to_owned()));
    assert_eq!(names(&edit), some(["A", "B", "New"]));
    edit.rename_sheet("A", "First").unwrap();
    edit.move_sheet("First", 2).unwrap();
    edit.rename_sheet("B", "A").unwrap();
    assert_eq!(names(&edit), some(["First", "A", "New"]));
    edit.delete_sheet("A").unwrap();
    edit.add_sheet("B", Some(0), None).unwrap();
    let after = [Some("First".to_owned()), None, Some("New".to_owned())];
    assert_eq!(names(&edit), after);
}

#[test]
fn a_sheet_that_is_missing_or_that_no_reference_can_name_has_no_key() {
    let edit = open(&["A", "B[1]"], "");
    assert_eq!(
        edit.sheet_key("C"),
        Err(StructureError::SheetMissing { name: "C".into() })
    );
    assert_eq!(
        edit.sheet_key("b[1]"),
        Err(StructureError::SheetNameInvalid {
            name: "B[1]".into(),
            reason: SheetNameFault::Character,
        })
    );
}

#[test]
fn a_location_quotes_the_sheet_as_a_formula_does_and_writes_one_cell_alone() {
    assert_eq!(at("Report", "B2"), "Report!B2");
    assert_eq!(at("My Data", "D9:C4"), "'My Data'!C4:D9");
    assert_eq!(at("It's", "A1"), "'It''s'!A1");
    assert_eq!(at("Data_x0041_", "A1"), "Data_x0041_!A1");
}

#[test]
fn a_defined_name_is_found_in_the_scopes_of_the_workbook_and_of_the_sheet() {
    let names = concat!(
        "<definedNames>",
        r#"<definedName name="R_x0061_te">1</definedName>"#,
        r#"<definedName name="Local" localSheetId="1">1</definedName>"#,
        r#"<definedName name="Lost" localSheetId="9">1</definedName>"#,
        "</definedNames>"
    );
    let mut edit = open(&["A", "B"], names);
    let has = |edit: &crate::structure::StructureEdit<'_>, name: &str, sheet: &str| {
        edit.has_defined_name(name, sheet).unwrap()
    };
    assert!(has(&edit, "RATE", "A"));
    assert!(has(&edit, "local", "b"));
    for (name, sheet) in [("Local", "A"), ("Lost", "A"), ("Lost", "B"), ("Other", "A")] {
        assert!(!has(&edit, name, sheet), "{name} on {sheet}");
    }
    edit.set_defined_name("Other", None, "1").unwrap();
    edit.remove_defined_name("Rate", None).unwrap();
    assert!(has(&edit, "Other", "A") && !has(&edit, "Rate", "A"));
    assert_eq!(
        edit.has_defined_name("Other", "C"),
        Err(StructureError::SheetMissing { name: "C".into() })
    );
}

#[test]
fn a_defined_name_is_no_longer_found_once_every_definition_of_it_is_gone() {
    let names = concat!(
        "<definedNames>",
        r#"<definedName name="Twice">1</definedName>"#,
        r#"<definedName name="TWICE">2</definedName>"#,
        r#"<definedName name="Twice" localSheetId="1">3</definedName>"#,
        r#"<definedName name="Lost" localSheetId="9">1</definedName>"#,
        "</definedNames>"
    );
    let mut edit = open(&["A", "B"], names);
    let has = |edit: &crate::structure::StructureEdit<'_>, sheet: &str| {
        // The index of the names is always that of the names.
        let state = &edit.state;
        let listed = state.names.iter().map(|n| (n.scope, n.folded.clone()));
        assert_eq!(
            listed.collect::<std::collections::HashSet<_>>(),
            state.names_held
        );
        edit.has_defined_name("twice", sheet).unwrap()
    };
    assert!(has(&edit, "A") && has(&edit, "B"));
    edit.remove_defined_name("Twice", None).unwrap();
    assert!(!has(&edit, "A") && has(&edit, "B"));
    edit.set_defined_name("twice", Some("B"), "4").unwrap();
    edit.rename_sheet("B", "C").unwrap();
    edit.set_filter_name("C", Some(CellRange::parse("A1:B2").unwrap()))
        .unwrap();
    assert!(has(&edit, "C"));
    edit.set_filter_name("C", None).unwrap();
    edit.delete_sheet("C").unwrap();
    edit.add_sheet("B", None, None).unwrap();
    assert!(!has(&edit, "B"));
}
