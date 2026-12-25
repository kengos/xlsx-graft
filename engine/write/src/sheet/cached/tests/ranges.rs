//! `CachedValues` on the cells of the range of an array formula: which cells
//! have their `v` removed, where a cell with no `r` is, and which ranges are not used.

use super::{NS, STRICT_NS, assert_cells, rewritten};

/// Asserts that `CachedValues` writes the worksheet of the rows `expected`
/// for the worksheet of the rows `rows`.
fn assert_rows(rows: &str, expected: &str) {
    let sheet = |rows: &str| {
        format!(r#"<worksheet xmlns="{NS}"><sheetData>{rows}</sheetData></worksheet>"#)
    };
    assert_eq!(rewritten(&sheet(rows)), sheet(expected), "{rows}");
}

/// Asserts that `CachedValues` writes `rows` as they came.
fn assert_kept(rows: &str) {
    assert_rows(rows, rows);
}

#[test]
fn the_v_of_the_cells_inside_the_range_of_an_array_formula_is_removed_and_of_those_around_it_is_not()
 {
    assert_rows(
        r#"<row r="1"><c r="B1"><v>1</v></c><c r="C1"><v>2</v></c></row><row r="2"><c r="A2"><v>3</v></c><c r="B2"><f t="array" ref="B2:C3">E1:F2</f><v>4</v></c><c r="C2"><v>5</v></c><c r="D2"><v>6</v></c></row><row r="3"><c r="A3"><v>7</v></c><c r="B3"><v>8</v></c><c r="C3"><v>9</v></c><c r="D3"><v>10</v></c></row><row r="4"><c r="B4"><v>11</v></c><c r="C4"><v>12</v></c></row>"#,
        r#"<row r="1"><c r="B1"><v>1</v></c><c r="C1"><v>2</v></c></row><row r="2"><c r="A2"><v>3</v></c><c r="B2"><f t="array" ref="B2:C3">E1:F2</f></c><c r="C2"></c><c r="D2"><v>6</v></c></row><row r="3"><c r="A3"><v>7</v></c><c r="B3"></c><c r="C3"></c><c r="D3"><v>10</v></c></row><row r="4"><c r="B4"><v>11</v></c><c r="C4"><v>12</v></c></row>"#,
    );
}

#[test]
fn the_t_that_says_how_the_v_of_a_cell_inside_the_range_is_read_is_removed_with_it() {
    assert_cells(
        r#"<c r="A1"><f t="array" ref="A1:G1">A2:G2</f><v>1</v></c><c r="B1" s="2" t="str"><v>x</v></c><c r="C1" t="b"><v>1</v></c><c r="D1" t="e"><v>#N/A</v></c><c r="E1" t="d"><v>2026-01-01T00:00:00</v></c><c r="F1" t="s"><v>0</v></c><c r="G1" t="n"><v>1</v></c>"#,
        r#"<c r="A1"><f t="array" ref="A1:G1">A2:G2</f></c><c r="B1" s="2"></c><c r="C1"></c><c r="D1"></c><c r="E1"></c><c r="F1"></c><c r="G1" t="n"></c>"#,
    );
}

#[test]
fn a_cell_inside_the_range_with_an_is_or_without_a_v_is_written_as_it_came() {
    assert_cells(
        r#"<c r="A1"><f t="array" ref="A1:F1">A2:F2</f></c><c r="B1" t="inlineStr"><is><t>x</t></is></c><c r="C1" t="inlineStr"><v>1</v><is><t>x</t></is></c><c r="D1" t="str"/><c r="E1" t="str"></c><c r="F1" t="str"><extLst/></c>"#,
        r#"<c r="A1"><f t="array" ref="A1:F1">A2:F2</f></c><c r="B1" t="inlineStr"><is><t>x</t></is></c><c r="C1" t="inlineStr"><v>1</v><is><t>x</t></is></c><c r="D1" t="str"/><c r="E1" t="str"></c><c r="F1" t="str"><extLst/></c>"#,
    );
}

#[test]
fn what_surrounds_the_v_of_a_cell_inside_the_range_is_written() {
    assert_cells(
        "<c r=\"A1\"><f t=\"array\" ref=\"A1:C1\">A2:C2</f></c><c r='B1' s='2'>\n<v>1</v><extLst><ext uri=\"u\"/></extLst></c><c r=\"C1\"><v/></c><c r=\"D1\"><v>2</v></c>",
        "<c r=\"A1\"><f t=\"array\" ref=\"A1:C1\">A2:C2</f></c><c r='B1' s='2'>\n<extLst><ext uri=\"u\"/></extLst></c><c r=\"C1\"></c><c r=\"D1\"><v>2</v></c>",
    );
}

#[test]
fn a_comment_before_the_v_of_a_cell_inside_the_range_makes_the_cell_one_written_as_it_came() {
    let cells =
        r#"<c r="A1"><f t="array" ref="A1:B1">A2:B2</f></c><c r="B1" t="str"><!--a--><v>x</v></c>"#;
    assert_cells(cells, cells);
}

#[test]
fn each_of_the_ranges_side_by_side_ends_at_its_own_last_row() {
    assert_rows(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:A3">X1:X3</f></c><c r="B1"><f t="array" ref="B1:B2">Y1:Y2</f></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c><c r="C2"><f t="array" ref="C2">Z1</f><v>3</v></c></row><row r="3"><c r="A3"><v>4</v></c><c r="B3"><v>5</v></c><c r="C3"><v>6</v></c></row><row r="4"><c r="A4"><v>7</v></c></row>"#,
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:A3">X1:X3</f></c><c r="B1"><f t="array" ref="B1:B2">Y1:Y2</f></c></row><row r="2"><c r="A2"></c><c r="B2"></c><c r="C2"><f t="array" ref="C2">Z1</f></c></row><row r="3"><c r="A3"></c><c r="B3"><v>5</v></c><c r="C3"><v>6</v></c></row><row r="4"><c r="A4"><v>7</v></c></row>"#,
    );
}

#[test]
fn a_range_of_the_whole_sheet_holds_its_last_cell() {
    assert_rows(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:XFD1048576">X1</f></c><c r="XFD1"><v>1</v></c></row><row r="1048576"><c r="A1048576"><v>2</v></c><c r="XFD1048576"><v>3</v></c></row>"#,
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:XFD1048576">X1</f></c><c r="XFD1"></c></row><row r="1048576"><c r="A1048576"></c><c r="XFD1048576"></c></row>"#,
    );
}

#[test]
fn a_formula_that_is_not_an_array_formula_has_no_range() {
    assert_kept(
        r#"<row r="1"><c r="A1"><f t="shared" ref="A1:C1" si="0">X1</f></c><c r="B1"><v>1</v></c></row><row r="2"><c r="A2"><f t="dataTable" ref="A2:C2"/></c><c r="B2"><v>2</v></c></row><row r="3"><c r="A3"><f ref="A3:C3">X1</f></c><c r="B3"><v>3</v></c></row>"#,
    );
}

#[test]
fn a_ref_that_is_absent_or_is_not_a_range_of_the_sheet_is_not_used() {
    assert_kept(
        r#"<row r="1"><c r="A1"><f t="array">X1</f></c><c r="B1"><v>1</v></c></row><row r="2"><c r="A2"><f t="array" ref="">X1</f></c><c r="B2"><v>2</v></c></row><row r="3"><c r="A3"><f t="array" ref="A3:XFE3">X1</f></c><c r="B3"><v>3</v></c></row><row r="4"><c r="A4"><f t="array" ref="A4:B99999999999999999999">X1</f></c><c r="B4"><v>4</v></c></row>"#,
    );
}

#[test]
fn a_range_whose_top_left_cell_does_not_hold_the_formula_is_not_used() {
    assert_kept(
        r#"<row r="2"><c r="B2"><f t="array" ref="A1:C3">X1</f></c><c r="C2"><v>1</v></c></row><row r="3"><c r="B3"><v>2</v></c></row><row r="4"><c r="A4"><f t="array" ref="A5:B5">X1</f></c></row><row r="5"><c r="A5"><v>3</v></c><c r="B5"><v>4</v></c></row>"#,
    );
}

#[test]
fn a_range_whose_formula_is_in_another_cell_of_its_top_row_is_not_used() {
    assert_kept(
        r#"<row r="1"><c r="A1"><v>1</v></c><c r="B1"><f t="array" ref="A1:C1">X1</f></c><c r="C1"><v>2</v></c></row>"#,
    );
}

#[test]
fn the_ref_of_an_f_that_is_not_the_first_child_is_not_used() {
    assert_kept(
        r#"<row r="1"><c r="A1"><v>1</v><f t="array" ref="A1:C1">X1</f></c><c r="B1"><v>2</v></c></row><row r="2"><c r="A2"><!--a--><f t="array" ref="A2:C2">X1</f><v>3</v></c><c r="B2"><v>4</v></c></row>"#,
    );
}

#[test]
fn a_cell_or_a_row_with_no_r_is_in_the_column_or_the_row_after_the_previous_one() {
    assert_rows(
        r#"<row><c><v>1</v></c><c><f t="array" ref="B1:C3">X1</f></c><c><v>2</v></c><c><v>3</v></c></row><row/><row><c/><c><v>4</v></c><c r="C3"><v>5</v></c><c><v>6</v></c></row><row><c r="B4"><v>7</v></c></row>"#,
        r#"<row><c><v>1</v></c><c><f t="array" ref="B1:C3">X1</f></c><c></c><c><v>3</v></c></row><row/><row><c/><c></c><c r="C3"></c><c><v>6</v></c></row><row><c r="B4"><v>7</v></c></row>"#,
    );
}

#[test]
fn a_cell_whose_place_is_not_known_is_in_no_range() {
    // `B2` is not a cell of row 1 and `x` is not a cell; the cell after `x`
    // has no `r`, and the cell before it is not known. The row `x` has no
    // number, and neither has the row after it, which has no `r`.
    assert_kept(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:E9">X1</f></c><c r="B2"><v>1</v></c><c r="x"><v>2</v></c><c><v>3</v></c></row><row r="x"><c r="A2"><v>4</v></c><c><v>5</v></c></row><row><c r="A3"><v>6</v></c><c><v>7</v></c></row>"#,
    );
}

#[test]
fn a_cell_after_one_whose_place_is_not_known_is_in_the_range_by_its_own_r() {
    assert_rows(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:E9">X1</f></c><c r="x"><v>1</v></c><c r="C1"><v>2</v></c></row><row r="x"/><row r="3"><c><v>3</v></c></row>"#,
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:E9">X1</f></c><c r="x"><v>1</v></c><c r="C1"></c></row><row r="x"/><row r="3"><c></c></row>"#,
    );
}

#[test]
fn a_cell_past_the_last_column_is_in_no_range() {
    assert_kept(
        r#"<row r="1"><c r="XFC1"><f t="array" ref="XFC1:XFD2">X1</f></c></row><row r="2"><c r="XFC2"/><c r="XFD2"/><c><v>1</v></c></row>"#,
    );
}

#[test]
fn from_the_first_cell_out_of_order_no_cell_is_in_a_range() {
    // Row 1 comes again after row 2: from there on, neither the range read
    // before it (A1:A9) nor the one read after it (C4:C9) is used.
    assert_rows(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:A9">X1</f></c></row><row r="2"><c r="A2"><v>1</v></c></row><row r="1"><c r="A1"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row><row r="4"><c r="C4"><f t="array" ref="C4:C9">X1</f></c></row><row r="5"><c r="A5"><v>4</v></c><c r="C5"><v>5</v></c></row>"#,
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:A9">X1</f></c></row><row r="2"><c r="A2"></c></row><row r="1"><c r="A1"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row><row r="4"><c r="C4"><f t="array" ref="C4:C9">X1</f></c></row><row r="5"><c r="A5"><v>4</v></c><c r="C5"><v>5</v></c></row>"#,
    );
}

#[test]
fn a_cell_that_comes_twice_is_out_of_order() {
    assert_kept(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:B1">X1</f></c><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row>"#,
    );
}

#[test]
fn a_cell_that_comes_again_after_one_whose_place_is_not_known_is_out_of_order() {
    assert_kept(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:B1">X1</f></c><c r="x"><v>1</v></c><c r="A1"><v>2</v></c><c r="B1"><v>3</v></c></row>"#,
    );
}

#[test]
fn a_range_of_the_first_branch_of_alternate_content_is_not_used_in_the_second() {
    let mc = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    let rows = |second: &str| {
        format!(
            r#"<mc:AlternateContent {mc}><mc:Choice Requires="x"><row r="1"><c r="A1"><f t="array" ref="A1:A3">X1</f></c></row><row r="2"><c r="A2">{second}</c></row></mc:Choice><mc:Fallback><row r="1"><c r="A1"><v>2</v></c></row><row r="2"><c r="A2"><v>3</v></c></row><row r="3"><c r="A3"><v>4</v></c></row></mc:Fallback></mc:AlternateContent>"#
        )
    };
    assert_rows(&rows("<v>1</v>"), &rows(""));
}

#[test]
fn ranges_over_the_same_column_leave_the_values_between_and_beside_them() {
    assert_rows(
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:C2">X1</f></c></row><row r="2"><c r="B2"><v>1</v></c></row><row r="3"><c r="B3"><v>2</v></c></row><row r="4"><c r="B4"><f t="array" ref="B4:B6">X1</f></c></row><row r="5"><c r="A5"><v>3</v></c><c r="B5"><v>4</v></c><c r="C5"><v>5</v></c></row>"#,
        r#"<row r="1"><c r="A1"><f t="array" ref="A1:C2">X1</f></c></row><row r="2"><c r="B2"></c></row><row r="3"><c r="B3"><v>2</v></c></row><row r="4"><c r="B4"><f t="array" ref="B4:B6">X1</f></c></row><row r="5"><c r="A5"><v>3</v></c><c r="B5"></c><c r="C5"><v>5</v></c></row>"#,
    );
}

#[test]
fn a_ref_with_its_corners_in_the_other_order_or_blanks_around_it_is_a_range() {
    assert_rows(
        r#"<row r="1"><c r="A1"><f t="array" ref=" B2:A1 ">X1</f></c></row><row r="2"><c r="B2"><v>1</v></c><c r="C2"><v>2</v></c></row>"#,
        r#"<row r="1"><c r="A1"><f t="array" ref=" B2:A1 ">X1</f></c></row><row r="2"><c r="B2"></c><c r="C2"><v>2</v></c></row>"#,
    );
}

#[test]
fn the_cells_of_a_prefixed_strict_worksheet_are_in_the_range_too() {
    let sheet = |cell: &str| {
        format!(
            r#"<x:worksheet xmlns:x="{STRICT_NS}"><x:sheetData><x:row r="1"><x:c r="A1"><x:f t="array" ref="A1:B1">X1</x:f></x:c>{cell}</x:row></x:sheetData></x:worksheet>"#
        )
    };
    assert_eq!(
        rewritten(&sheet(
            r#"<x:c r="B1" t="str"><x:v>x</x:v></x:c><x:c r="C1"><x:v>1</x:v></x:c>"#
        )),
        sheet(r#"<x:c r="B1"></x:c><x:c r="C1"><x:v>1</x:v></x:c>"#)
    );
}
