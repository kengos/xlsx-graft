//! `StructureEdit::date_system`: the date system of the workbook opened,
//! from its `workbookPr` and the `conformance` of its root.

use super::{StructureEdit, package};
use crate::WriteLimits;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::Diagnostics;

#[test]
fn the_edit_says_the_date_system_of_the_workbook_opened() {
    for (before, expected) in [
        ("", DateSystem::Compatibility1900),
        (r#"<workbookPr date1904="1"/>"#, DateSystem::Base1904),
    ] {
        let mut package = package(before, &[("Alpha", "")], "", &[]);
        let mut diagnostics = Diagnostics::new();
        let edit = StructureEdit::open(&mut package, &WriteLimits::default(), &mut diagnostics);
        assert_eq!(edit.unwrap().unwrap().date_system(), expected, "{before}");
    }
}
