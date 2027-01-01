//! `sheet_key`, `sheet_name`, `has_defined_name` and `link_location`: what a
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
        keys.map(|key| edit.sheet_name(key).map(str::to_owned))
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
