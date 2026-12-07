//! Tests for `CachedValues`, on worksheet parts written as text: each
//! compares the whole text it writes.

use super::CachedValues;
use crate::{PartRewriter, WriteLimits};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const STRICT_NS: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";

/// The text `CachedValues` writes for `input`.
fn rewritten(input: &str) -> String {
    let mut out = Vec::new();
    let mut rewriter = CachedValues::new(WriteLimits::default());
    rewriter.rewrite(&mut input.as_bytes(), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// A worksheet of the main namespace whose one row holds `cells`.
fn sheet(cells: &str) -> String {
    format!(
        r#"<worksheet xmlns="{NS}"><sheetData><row r="1">{cells}</row></sheetData></worksheet>"#
    )
}

/// Asserts that `CachedValues` writes the worksheet around `expected` for the
/// worksheet around `cells`.
fn assert_cells(cells: &str, expected: &str) {
    assert_eq!(rewritten(&sheet(cells)), sheet(expected), "{cells}");
}

#[test]
fn the_type_of_a_text_boolean_error_or_date_formula_cell_is_removed_with_its_value() {
    assert_cells(
        r#"<c r="A1" t="str"><f>B1</f><v>x</v></c><c r="A2" t="b"><f>B1</f><v>1</v></c><c r="A3" t="e"><f>B1</f><v>#N/A</v></c><c r="A4" t="d"><f>B1</f><v>2026-01-01T00:00:00</v></c>"#,
        r#"<c r="A1"><f>B1</f></c><c r="A2"><f>B1</f></c><c r="A3"><f>B1</f></c><c r="A4"><f>B1</f></c>"#,
    );
}

#[test]
fn only_the_v_of_the_first_cell_of_an_array_formula_range_is_removed() {
    // A2 has no `f`, so A2 is not a formula cell and `CachedValues` writes its `v`
    // unchanged.
    assert_cells(
        r#"<c r="A1"><f t="array" ref="A1:A2">B1:B2</f><v>1</v></c><c r="A2"><v>2</v></c>"#,
        r#"<c r="A1"><f t="array" ref="A1:A2">B1:B2</f></c><c r="A2"><v>2</v></c>"#,
    );
}

#[test]
fn the_other_types_of_a_formula_cell_stay_and_its_value_is_removed() {
    assert_cells(
        r#"<c r="A1" t="n"><f>B1</f><v>1</v></c><c r="A2" t="s"><f>B1</f><v>0</v></c><c r="A3" t="inlineStr"><f>B1</f><v>1</v></c><c r="A4"><f>B1</f><v>1</v></c>"#,
        r#"<c r="A1" t="n"><f>B1</f></c><c r="A2" t="s"><f>B1</f></c><c r="A3" t="inlineStr"><f>B1</f></c><c r="A4"><f>B1</f></c>"#,
    );
}

#[test]
fn an_empty_f_and_a_shared_formula_are_formulas_too() {
    assert_cells(
        r#"<c r="A1" t="str"><f/><v>x</v></c><c r="A2" t="str"><f t="shared" ref="A2:A3" si="0">B2</f><v>x</v></c><c r="A3" t="e"><f t="shared" si="0"/><v>#N/A</v></c>"#,
        r#"<c r="A1"><f/></c><c r="A2"><f t="shared" ref="A2:A3" si="0">B2</f></c><c r="A3"><f t="shared" si="0"/></c>"#,
    );
}

#[test]
fn an_empty_v_and_a_v_with_children_are_removed_and_what_follows_them_is_written() {
    assert_cells(
        r#"<c r="A1" t="str"><f>B1</f><v/><extLst><ext uri="u"/></extLst></c><c r="A2" t="b"><f>B1</f><v><x>1</x></v></c>"#,
        r#"<c r="A1"><f>B1</f><extLst><ext uri="u"/></extLst></c><c r="A2"><f>B1</f></c>"#,
    );
}

#[test]
fn a_cell_with_no_children_is_written_as_it_came() {
    assert_cells(
        r#"<c/><c r="A1" t="str"/><c r="A2" t="e"></c>"#,
        r#"<c/><c r="A1" t="str"/><c r="A2" t="e"></c>"#,
    );
}

#[test]
fn a_cell_whose_first_child_is_not_f_is_written_as_it_came() {
    let cells = r#"<c r="A1" t="s"><v>0</v></c><c r="A2" t="inlineStr"><is><t>x</t></is></c><c r="A3" t="str"><v>x</v><f>B1</f></c><c r="A4" t="str"><extLst/><f>B1</f><v>x</v></c>"#;
    assert_cells(cells, cells);
}

#[test]
fn a_blank_before_the_f_is_written_before_it() {
    assert_cells(
        "<c r=\"A1\" t=\"str\">\n<f>B1</f><v>x</v></c>",
        "<c r=\"A1\">\n<f>B1</f></c>",
    );
}

#[test]
fn a_blank_and_then_the_end_of_the_cell_is_written_as_it_came() {
    assert_cells(
        r#"<c r="A1" t="str"> </c><c r="A2" t="str">
</c>"#,
        r#"<c r="A1" t="str"> </c><c r="A2" t="str">
</c>"#,
    );
}

#[test]
fn a_comment_text_or_instruction_before_the_f_makes_the_cell_one_written_as_it_came() {
    // A6: the XML reader returns `&#32;` as an event of its own, so the cell
    // is written as it came by the branch of any event that is not text, not
    // by the one of a second text event of blanks.
    let cells = "<c r=\"A1\" t=\"str\"><!--a--><f>B1</f><v>x</v></c><c r=\"A2\" t=\"str\"> <!--a--><f>B1</f><v>x</v></c><c r=\"A3\" t=\"str\">x<f>B1</f><v>x</v></c><c r=\"A4\" t=\"str\"><?p?><f>B1</f><v>x</v></c><c r=\"A5\" t=\"str\"><![CDATA[ ]]><f>B1</f><v>x</v></c><c r=\"A6\" t=\"str\"> &#32;<f>B1</f><v>x</v></c>";
    assert_cells(cells, cells);
}

#[test]
fn the_start_tag_of_a_cell_whose_t_is_removed_is_written_again_and_the_others_as_they_came() {
    assert_cells(
        "<c r='A1' s='2' t='str'><f>B1</f><v>x</v></c><c r='A2' s='2'><f>B1</f><v>x</v></c>",
        "<c r=\"A1\" s=\"2\"><f>B1</f></c><c r='A2' s='2'><f>B1</f></c>",
    );
}

#[test]
fn the_v_of_a_cell_inside_alternate_content_is_removed_like_any_other() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let wrap = |cell: &str| {
        format!(
            r#"<worksheet xmlns="{NS}" xmlns:mc="{mc}"><sheetData><mc:AlternateContent><mc:Choice Requires="x"><row r="1">{cell}</row></mc:Choice></mc:AlternateContent></sheetData></worksheet>"#
        )
    };
    assert_eq!(
        rewritten(&wrap(r#"<c r="A1" t="str"><f>B1</f><v>x</v></c>"#)),
        wrap(r#"<c r="A1"><f>B1</f></c>"#)
    );
}

#[test]
fn the_attributes_other_than_t_stay_as_they_were() {
    assert_cells(
        r#"<c r="A1" cm="1" s="2" t="str" vm="3"><f>B1</f><v>x</v></c>"#,
        r#"<c r="A1" cm="1" s="2" vm="3"><f>B1</f></c>"#,
    );
}

#[test]
fn a_prefixed_main_namespace_is_read_as_the_main_namespace() {
    let input = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:sheetData><x:row r="1"><x:c r="A1" t="str"><x:f>B1</x:f><x:v>x</x:v></x:c></x:row></x:sheetData></x:worksheet>"#
    );
    let expected = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:sheetData><x:row r="1"><x:c r="A1"><x:f>B1</x:f></x:c></x:row></x:sheetData></x:worksheet>"#
    );
    assert_eq!(rewritten(&input), expected);
}

#[test]
fn the_strict_namespace_is_read_as_the_main_namespace() {
    let input = format!(
        r#"<worksheet xmlns="{STRICT_NS}"><sheetData><row r="1"><c r="A1" t="e"><f>B1</f><v>#N/A</v></c></row></sheetData></worksheet>"#
    );
    let expected = format!(
        r#"<worksheet xmlns="{STRICT_NS}"><sheetData><row r="1"><c r="A1"><f>B1</f></c></row></sheetData></worksheet>"#
    );
    assert_eq!(rewritten(&input), expected);
}

#[test]
fn an_f_or_a_v_of_another_namespace_is_not_one() {
    let other = r#"<c r="A1" t="str"><o:f xmlns:o="urn:other">B1</o:f><v>x</v></c>"#;
    assert_cells(other, other);
    assert_cells(
        r#"<c r="A2" t="str"><f>B1</f><o:v xmlns:o="urn:other">x</o:v><v>y</v></c>"#,
        r#"<c r="A2"><f>B1</f><o:v xmlns:o="urn:other">x</o:v></c>"#,
    );
}

#[test]
fn what_is_outside_the_cells_is_written_as_it_came() {
    let input = format!(
        "<?xml version=\"1.0\"?>\n<worksheet xmlns=\"{NS}\"><!--c--><sheetViews/><sheetData><row r=\"1\"><c r=\"A1\" t=\"str\"><f>B1</f><v>x</v></c></row></sheetData><v>keep</v></worksheet>"
    );
    let expected = format!(
        "<?xml version=\"1.0\"?>\n<worksheet xmlns=\"{NS}\"><!--c--><sheetViews/><sheetData><row r=\"1\"><c r=\"A1\"><f>B1</f></c></row></sheetData><v>keep</v></worksheet>"
    );
    assert_eq!(rewritten(&input), expected);
}
