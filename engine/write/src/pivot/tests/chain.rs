//! `PivotRefresh::apply` after `StructureEdit::apply` on the same
//! `PackageEdit`: the cache of a sheet renamed is marked for the sheet's part
//! and has the new name, the order of the two gives the same part, and the
//! cache a sheet's delete removes is left out.

use super::{CACHE1, DATA, PivotRefresh, Run, Spec, cache, finish, open, part, zip};
use crate::structure::StructureEdit;
use crate::{PackageEdit, WriteLimits};
use xlsx_graft_diagnostics::Diagnostics;

const SOURCE: &str = r#"<worksheetSource ref="A1:C5" sheet="Data"/>"#;

/// Applies `act`'s changes with a `StructureEdit` and the pivot refresh for
/// the sheet part `DATA`, in the order `structure_first` says, and writes the
/// package.
fn chained(
    caches: &[String],
    cache_owner: usize,
    structure_first: bool,
    act: impl FnOnce(&mut StructureEdit<'static>),
) -> Run {
    let spec = Spec {
        cache_owner,
        ..Spec::two(caches)
    };
    let mut package = open(zip(&spec));
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    act(&mut structure);
    let pivot = PivotRefresh::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    assert!(diagnostics.records().is_empty());
    let mut edit = PackageEdit::new(package);
    let given = [part(DATA)];
    let marked = if structure_first {
        structure.apply(&mut edit).unwrap();
        pivot.apply(&mut edit, &given).unwrap()
    } else {
        let marked = pivot.apply(&mut edit, &given).unwrap();
        structure.apply(&mut edit).unwrap();
        marked
    };
    finish(edit, marked)
}

#[test]
fn a_cache_of_a_sheet_renamed_is_marked_and_has_the_new_name_in_either_order() {
    let caches = [cache(SOURCE)];
    let rename = |edit: &mut StructureEdit<'static>| edit.rename_sheet("Data", "Renamed").unwrap();
    let first = chained(&caches, 0, true, rename);
    let second = chained(&caches, 0, false, rename);
    let expected = super::cache_with(
        r#"invalid="1" refreshOnLoad="1""#,
        r#"<worksheetSource ref="A1:C5" sheet="Renamed"/>"#,
    );
    for run in [&first, &second] {
        assert_eq!(run.marked, [CACHE1]);
        assert_eq!(run.part(CACHE1).as_deref(), Some(expected.as_str()));
    }
}

#[test]
fn a_cache_a_sheets_delete_removes_is_left_out() {
    let caches = [cache(SOURCE)];
    let run = chained(&caches, 2, true, |edit| edit.delete_sheet("Data").unwrap());
    assert_eq!(run.marked, Vec::<String>::new());
    assert_eq!(run.part(CACHE1), None);
}

#[test]
fn a_cache_that_stays_after_a_delete_is_marked() {
    let caches = [cache(SOURCE)];
    let run = chained(&caches, 0, true, |edit| edit.delete_sheet("Alpha").unwrap());
    assert_eq!(run.marked, [CACHE1]);
}
