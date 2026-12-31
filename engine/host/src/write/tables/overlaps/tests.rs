//! `Around::check` and `Around::check_replaced`: the refusal of each kind of overlap, at the line of its
//! op with the range of the other as the hint, and which of several is
//! reported.

use super::{Around, PlacedTable};
use crate::write::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal::{
    self, AutoFilterTable, MergeTable, TableMerge, TableOverlap,
};
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::NewTable;

/// The parts of a refusal: line, op, pointer, reason, hint.
type Refused = (u64, String, String, OpRefusal, String);

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn ranges(texts: &[&str]) -> Vec<CellRange> {
    texts.iter().map(|text| range(text)).collect()
}

/// The table of the op on line `line` over `text`.
fn placed((line, text): (u64, &str)) -> PlacedTable {
    PlacedTable {
        line,
        table: NewTable {
            name: String::new(),
            range: range(text),
            columns: Vec::new(),
            style: None,
            filter_buttons: true,
        },
    }
}

/// What a sheet holds, as text: the tables and the merged ranges it had, the
/// ranges of the `merge` ops with their lines, and the filter.
#[derive(Default)]
struct Sheet<'a> {
    tables: &'a [&'a str],
    merged: &'a [&'a str],
    merges: &'a [(&'a str, u64)],
    filter: Option<(&'a str, Option<u64>)>,
}

/// The refusal of what `check` compares with `sheet`.
fn refusal(
    sheet: &Sheet<'_>,
    check: impl FnOnce(&Around<'_>) -> Result<(), Stop>,
) -> Option<Refused> {
    let merges = sheet.merges.iter();
    let merges: Vec<(CellRange, u64)> = merges.map(|(text, line)| (range(text), *line)).collect();
    let around = Around {
        tables: &ranges(sheet.tables),
        merged: &ranges(sheet.merged),
        merges: &merges,
        filter: sheet.filter.map(|(text, line)| (range(text), line)),
    };
    let stop = check(&around).err()?;
    let Stop::Refused(refused) = stop else {
        panic!("not refused: {stop:?}");
    };
    assert_eq!(refused.extra, Extra::default());
    Some((
        refused.line,
        refused.op,
        refused.pointer,
        refused.reason,
        refused.hint,
    ))
}

/// The refusal of adding the tables `added` to `sheet`.
fn found(sheet: &Sheet<'_>, added: &[(u64, &str)]) -> Option<Refused> {
    let added: Vec<PlacedTable> = added.iter().copied().map(placed).collect();
    refusal(sheet, |around| around.check(&added))
}

/// The refusal of the `addTable` op on line `line`, at `/at`.
fn at_table(line: u64, reason: OpRefusal, hint: &str) -> Option<Refused> {
    let (op, pointer) = ("addTable".to_owned(), "/at".to_owned());
    Some((line, op, pointer, reason, hint.to_owned()))
}

/// The refusal of the op `op` on line `line`, at `/range`.
fn at_range(line: u64, op: &str, reason: OpRefusal, hint: &str) -> Option<Refused> {
    let (op, pointer) = (op.to_owned(), "/range".to_owned());
    Some((line, op, pointer, reason, hint.to_owned()))
}

#[test]
fn a_table_that_only_touches_the_others_is_taken() {
    let sheet = Sheet {
        tables: &["A1:B3", "H1:H9"],
        merged: &["C4:D5"],
        merges: &[("A4:B4", 9), ("E1:F1", 3)],
        filter: Some(("C6:D9", Some(4))),
    };
    assert_eq!(found(&sheet, &[(5, "C1:D3"), (6, "E2:G9")]), None);
    assert_eq!(found(&Sheet::default(), &[]), None);
}

#[test]
fn a_table_over_another_is_refused_at_the_later_op_with_the_range_of_the_other() {
    let had = Sheet {
        tables: &["J1:K2", "A1:C5"],
        ..Sheet::default()
    };
    assert_eq!(
        found(&had, &[(5, "E1:F2"), (6, "C5:D9")]),
        at_table(6, TableOverlap, "A1:C5")
    );
    let two = [(5, "C3:D9"), (6, "F1:G2"), (8, "A1:C3")];
    assert_eq!(found(&had, &two[..1]), at_table(5, TableOverlap, "A1:C5"));
    assert_eq!(
        found(&Sheet::default(), &two),
        at_table(8, TableOverlap, "C3:D9")
    );
    // The tables the sheet had are not compared with one another.
    let wrong = Sheet {
        tables: &["A1:C5", "B2:D6"],
        ..Sheet::default()
    };
    assert_eq!(found(&wrong, &[(5, "F1:G2")]), None);
}

#[test]
fn a_merge_over_a_table_is_refused_at_the_merge_op_or_at_the_table_for_one_the_sheet_had() {
    let ops = Sheet {
        merges: &[("A9:B9", 3), ("D4:E4", 7)],
        ..Sheet::default()
    };
    let added = [(5, "G1:H2"), (6, "C1:D4")];
    assert_eq!(
        found(&ops, &added),
        at_range(7, "merge", MergeTable, "C1:D4")
    );
    let had = Sheet {
        merged: &["A9:B9", "D4:E4"],
        ..Sheet::default()
    };
    assert_eq!(found(&had, &added), at_table(6, TableMerge, "D4:E4"));
}

#[test]
fn a_filter_over_a_table_is_refused_at_the_filter_op_or_at_the_table_for_one_the_sheet_had() {
    let added = [(5, "E1:F2"), (6, "C1:D4"), (7, "A9:B9")];
    let sheet = |filter| Sheet {
        tables: &["H1:I4", "K1:L4"],
        filter,
        ..Sheet::default()
    };
    // The first table is the hint, the ones the sheet had before those added.
    for (filter, hint) in [("D4:Z4", "H1:I4"), ("I4:K9", "H1:I4"), ("A4:F9", "C1:D4")] {
        assert_eq!(
            found(&sheet(Some((filter, Some(9)))), &added),
            at_range(9, "autoFilter", AutoFilterTable, hint),
            "{filter}"
        );
    }
    assert_eq!(
        found(&sheet(Some(("A4:F9", None))), &added),
        at_table(6, AutoFilterTable, "A4:F9")
    );
    // A table and a filter the sheet had are left as they are.
    assert_eq!(found(&sheet(Some(("H1:I4", None))), &added), None);
    assert_eq!(found(&sheet(Some(("H1:I4", None))), &[]), None);
    assert_eq!(
        found(&sheet(Some(("L4:M4", Some(3)))), &[]),
        at_range(3, "autoFilter", AutoFilterTable, "K1:L4")
    );
}

#[test]
fn of_several_overlaps_the_tables_come_first_then_the_merges_then_the_filter() {
    let mut sheet = Sheet {
        tables: &["B2:C3"],
        merged: &["B3:C3"],
        merges: &[("A1:B1", 3)],
        filter: Some(("A1:F9", Some(2))),
    };
    let added = [(5, "A1:B4")];
    assert_eq!(found(&sheet, &added), at_table(5, TableOverlap, "B2:C3"));
    sheet.tables = &[];
    assert_eq!(
        found(&sheet, &added),
        at_range(3, "merge", MergeTable, "A1:B4")
    );
    sheet.merges = &[];
    assert_eq!(found(&sheet, &added), at_table(5, TableMerge, "B3:C3"));
    sheet.merged = &[];
    assert_eq!(
        found(&sheet, &added),
        at_range(2, "autoFilter", AutoFilterTable, "A1:B4")
    );
}

#[test]
fn a_table_whose_rows_are_replaced_is_compared_with_what_the_sheet_had() {
    let found =
        |sheet: &Sheet<'_>| refusal(sheet, |around| around.check_replaced(range("B2:D9"), 4));
    let at_op = |reason, hint: &str| {
        Some((
            4,
            "replaceRows".to_owned(),
            String::new(),
            reason,
            hint.to_owned(),
        ))
    };
    let sheet = Sheet {
        merged: &["A1:B1", "D9:E9", "C3:C4"],
        filter: Some(("D5:F9", None)),
        ..Sheet::default()
    };
    assert_eq!(found(&sheet), at_op(TableMerge, "D9:E9"));
    let sheet = Sheet {
        merged: &["A1:B1"],
        ..sheet
    };
    assert_eq!(found(&sheet), at_op(AutoFilterTable, "D5:F9"));
    // The filter of an op, and what only touches the table.
    let filter = Some(("D5:F9", Some(3)));
    assert_eq!(found(&Sheet { filter, ..sheet }), None);
    let filter = Some(("E1:F9", None));
    let sheet = Sheet {
        merged: &["A2:A9", "B10:D10"],
        merges: &[("B2:C2", 2)],
        filter,
        ..Sheet::default()
    };
    assert_eq!(found(&sheet), None);
}
