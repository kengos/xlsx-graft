//! `add_table_name`: the names a table may have, the ones that are taken, and
//! what frees them.

use super::{TABLE, applied, defined, open, open_zip, zip};
use crate::WriteLimits;
use crate::structure::edit::StructureEdit;
use crate::structure::{DefinedNameFault, StructureError, TableNameError};
use xlsx_graft_diagnostics::Diagnostics;

fn taken(name: &str, other: &str) -> Result<(), TableNameError> {
    Err(TableNameError::Taken {
        name: name.to_owned(),
        other: other.to_owned(),
    })
}

/// The edit of a workbook of the sheets `A` and `B` with the table `Sales`
/// (its `displayName`; its `name` is `Inn_x0065_r`).
fn with_table() -> StructureEdit<'static> {
    let table = r#"<table name="Inn_x0065_r" displayName="Sales"/>"#;
    let extra = [("xl/tables/table1.xml", TABLE, table)];
    let mut package = open_zip(zip("", &[("A", ""), ("B", "")], "", &extra));
    StructureEdit::open(
        &mut package,
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap()
}

#[test]
fn a_name_is_refused_for_the_rule_of_a_defined_name_of_the_workbook_it_breaks() {
    let mut edit = open(&["A"], "");
    for (name, reason) in [
        ("", DefinedNameFault::Character),
        ("a b", DefinedNameFault::Character),
        ("A1", DefinedNameFault::Reference),
        ("r1c1", DefinedNameFault::Reference),
        ("true", DefinedNameFault::Boolean),
        ("_xlnm.Other", DefinedNameFault::ReservedPrefix),
        ("_xlnm.Print_Area", DefinedNameFault::BuiltinScope),
    ] {
        let refused = Err(TableNameError::Invalid {
            name: name.to_owned(),
            reason,
        });
        assert_eq!(edit.add_table_name("A", name), refused, "{name}");
    }
    let long = "x".repeat(255);
    assert_eq!(edit.add_table_name("A", &long), Ok(()));
    let refused = edit.add_table_name("A", &format!("{long}x"));
    assert!(
        matches!(&refused, Err(TableNameError::Invalid { reason, .. }) if *reason == DefinedNameFault::TooLong),
        "{refused:?}"
    );
    let missing = Err(TableNameError::SheetMissing {
        name: "Z".to_owned(),
    });
    assert_eq!(edit.add_table_name("Z", "T"), missing);
}

#[test]
fn a_name_a_table_or_a_defined_name_of_any_scope_has_is_taken() {
    let mut edit = with_table();
    assert_eq!(edit.add_table_name("A", "SALES"), taken("SALES", "Sales"));
    assert_eq!(edit.add_table_name("A", "inner"), taken("inner", "Inner"));
    assert_eq!(edit.add_table_name("a", "New"), Ok(()));
    assert_eq!(edit.add_table_name("B", "NEW"), taken("NEW", "New"));
    let names = defined(&[("R_x0061_te", "", "1"), ("Local", "1", "2")]);
    let mut edit = open(&["A", "B"], &names);
    assert_eq!(edit.add_table_name("A", "rate"), taken("rate", "Rate"));
    assert_eq!(edit.add_table_name("A", "LOCAL"), taken("LOCAL", "Local"));
}

#[test]
fn no_defined_name_may_have_the_name_of_a_table_added() {
    let mut edit = open(&["A"], "");
    edit.add_table_name("A", "Sales").unwrap();
    assert_eq!(
        edit.set_defined_name("sales", None, "1"),
        Err(StructureError::DefinedNameTable {
            name: "sales".to_owned(),
            table: "Sales".to_owned(),
        })
    );
}

#[test]
fn a_sheet_deleted_frees_the_names_of_its_tables_added_alone() {
    let mut edit = with_table();
    edit.add_table_name("A", "OnA").unwrap();
    edit.add_table_name("B", "OnB").unwrap();
    edit.rename_sheet("A", "C").unwrap();
    edit.delete_sheet("C").unwrap();
    assert_eq!(edit.add_table_name("B", "ona"), Ok(()));
    assert_eq!(edit.add_table_name("B", "onb"), taken("onb", "OnB"));
    // The table of the workbook that was opened is on the sheet that is left
    // or not: its name stays taken.
    assert_eq!(edit.add_table_name("B", "sales"), taken("sales", "Sales"));
}

#[test]
fn a_name_taken_changes_no_part() {
    let bytes = zip("", &[("A", "")], "", &[]);
    let output = applied(open_zip(bytes.clone()), |edit| {
        edit.add_table_name("A", "Sales").unwrap();
    });
    let untouched = applied(open_zip(bytes), |_| {});
    assert_eq!(
        output.part("/xl/workbook.xml"),
        untouched.part("/xl/workbook.xml")
    );
}
