//! What `recalculate_on_load` writes: `fullCalcOnLoad` on the workbook's
//! `calcPr` (added when it has none), and the calcChain part, its
//! relationship and its Override removed; and the refusal when the
//! relationships that target the calcChain part are not all read.

use super::{NS, Output, R, applied, package_raw};
use crate::structure::StructureEdit;
use crate::{PackageEdit, WriteError, WriteLimits};
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Package;
use xlsx_graft_spool::MemorySpools;

const STRICT_NS: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
const STRICT_R: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
const SHEET_MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const CHAIN_MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml";
const BOOK_MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const RELS_MEDIA: &str = "application/vnd.openxmlformats-package.relationships+xml";

/// A workbook part of the sheets `Alpha` and `Beta`, then `calc`.
fn workbook(calc: &str) -> String {
    format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/><sheet name="Beta" sheetId="2" r:id="rId2"/></sheets>{calc}</workbook>"#
    )
}

/// The relationships of the two sheets, then `more`.
fn rels(more: &str) -> String {
    let sheets: String = (1..=2)
        .map(|n| {
            format!(
                r#"<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
            )
        })
        .collect();
    format!("{sheets}{more}")
}

/// The relationship from the workbook part to the calcChain part.
fn chain_rel() -> String {
    format!(r#"<Relationship Id="rId7" Type="{R}/calcChain" Target="calcChain.xml"/>"#)
}

/// A package of the workbook with `calc` after its sheets and a calcChain
/// part.
fn with_chain(calc: &str) -> Package<Cursor<Vec<u8>>> {
    package_raw(
        &workbook(calc),
        &rels(&chain_rel()),
        2,
        &[("xl/calcChain.xml", CHAIN_MEDIA, "<calcChain/>")],
        "",
    )
}

/// The names of the parts of the package of `with_chain`.
fn names_with_chain() -> Vec<&'static str> {
    vec![
        "/_rels/.rels",
        "/xl/workbook.xml",
        "/xl/_rels/workbook.xml.rels",
        "/xl/worksheets/sheet1.xml",
        "/xl/worksheets/sheet2.xml",
        "/xl/calcChain.xml",
    ]
}

#[test]
fn a_calc_pr_gets_full_calc_on_load_and_nothing_else_changes() {
    let output = applied(with_chain(r#"<calcPr calcId="191029"/>"#), |edit| {
        edit.recalculate_on_load();
    });
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        workbook(r#"<calcPr calcId="191029" fullCalcOnLoad="1"/>"#)
    );
}

#[test]
fn a_workbook_without_a_calc_pr_is_given_one() {
    let output = applied(with_chain(""), |edit| edit.recalculate_on_load());
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        workbook(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
}

#[test]
fn a_calc_pr_that_already_asks_for_a_full_calculation_is_written_as_it_was() {
    let calc = r#"<calcPr calcId="1" fullCalcOnLoad="1"/>"#;
    let output = applied(with_chain(calc), |edit| edit.recalculate_on_load());
    assert_eq!(output.part("/xl/workbook.xml").unwrap(), workbook(calc));
    let output = applied(with_chain(r#"<calcPr fullCalcOnLoad="0"/>"#), |edit| {
        edit.recalculate_on_load();
        edit.recalculate_on_load();
    });
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        workbook(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
}

#[test]
fn a_strict_workbook_is_written_the_same_way_and_loses_its_calc_chain() {
    let text = format!(
        r#"<workbook xmlns="{STRICT_NS}" xmlns:r="{STRICT_R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{STRICT_R}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId7" Type="{STRICT_R}/calcChain" Target="calcChain.xml"/>"#
    );
    let package = package_raw(
        &text,
        &rels,
        1,
        &[("xl/calcChain.xml", CHAIN_MEDIA, "<calcChain/>")],
        "",
    );
    let output = applied(package, |edit| edit.recalculate_on_load());
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        format!(
            r#"<workbook xmlns="{STRICT_NS}" xmlns:r="{STRICT_R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/></sheets><calcPr fullCalcOnLoad="1"/></workbook>"#
        )
    );
    assert_eq!(
        output.names(),
        [
            "/_rels/.rels",
            "/xl/workbook.xml",
            "/xl/_rels/workbook.xml.rels",
            "/xl/worksheets/sheet1.xml"
        ]
    );
}

#[test]
fn the_calc_chain_part_its_relationship_and_its_override_are_removed() {
    let output = applied(with_chain(""), |edit| edit.recalculate_on_load());
    assert_eq!(
        output.names(),
        [
            "/_rels/.rels",
            "/xl/workbook.xml",
            "/xl/_rels/workbook.xml.rels",
            "/xl/worksheets/sheet1.xml",
            "/xl/worksheets/sheet2.xml"
        ]
    );
    let rel = |n: u32| {
        (
            format!("rId{n}"),
            format!("{R}/worksheet"),
            format!("/xl/worksheets/sheet{n}.xml"),
        )
    };
    assert_eq!(output.workbook_relationships(), [rel(1), rel(2)]);
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{RELS_MEDIA}"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{BOOK_MEDIA}"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{SHEET_MEDIA}"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="{SHEET_MEDIA}"/></Types>"#
    );
    assert_eq!(output.content_types(), types);
}

#[test]
fn a_workbook_without_a_calc_chain_keeps_all_its_parts() {
    let package = package_raw(&workbook(""), &rels(""), 2, &[], "");
    let output = applied(package, |edit| edit.recalculate_on_load());
    assert_eq!(
        output.names(),
        [
            "/_rels/.rels",
            "/xl/workbook.xml",
            "/xl/_rels/workbook.xml.rels",
            "/xl/worksheets/sheet1.xml",
            "/xl/worksheets/sheet2.xml"
        ]
    );
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        workbook(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
}

/// The parts of a package whose first sheet's Relationships part is not well
/// formed, so the relationships are not all known, with a calcChain part
/// when `chain`.
fn incomplete(chain: bool) -> Package<Cursor<Vec<u8>>> {
    let broken = ("xl/worksheets/_rels/sheet1.xml.rels", "", "<Relationships");
    let calc = ("xl/calcChain.xml", CHAIN_MEDIA, "<calcChain/>");
    let rels = if chain { rels(&chain_rel()) } else { rels("") };
    let extra: &[(&str, &str, &str)] = if chain { &[broken, calc] } else { &[broken] };
    package_raw(&workbook(""), &rels, 2, extra, "")
}

/// `apply` of an edit of `package` after `act`, with the output of the
/// `PackageEdit` when it was applied and its error when not.
fn apply(
    mut package: Package<Cursor<Vec<u8>>>,
    act: impl FnOnce(&mut StructureEdit<'static>),
) -> (Output, Result<(), WriteError>) {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut edit = StructureEdit::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    act(&mut edit);
    let mut package_edit = PackageEdit::new(package);
    let result = edit.apply(&mut package_edit).map(drop);
    let bytes = package_edit
        .finish(
            Vec::new(),
            &mut MemorySpools,
            &limits,
            &mut Diagnostics::new(),
        )
        .unwrap()
        .unwrap();
    (Output { bytes }, result)
}

#[test]
fn apply_returns_graph_incomplete_before_any_change_when_a_calc_chain_part_exists_and_relationships_are_not_all_read()
 {
    let (output, result) = apply(incomplete(true), |edit| edit.recalculate_on_load());
    assert!(
        matches!(result, Err(WriteError::GraphIncomplete)),
        "{result:?}"
    );
    let mut names = names_with_chain();
    names.insert(5, "/xl/worksheets/_rels/sheet1.xml.rels");
    assert_eq!(output.names(), names);
    assert!(output.holds(&workbook("")));
}

#[test]
fn apply_succeeds_with_relationships_not_all_read_when_there_is_no_calc_chain_part() {
    let (output, result) = apply(incomplete(false), |edit| edit.recalculate_on_load());
    result.unwrap();
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        workbook(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
}

#[test]
fn a_sheet_deleted_in_the_same_edit_does_not_remove_the_calc_chain_part_a_second_time() {
    let output = applied(with_chain(""), |edit| {
        edit.recalculate_on_load();
        edit.delete_sheet("Beta").unwrap();
    });
    assert_eq!(
        output.names(),
        [
            "/_rels/.rels",
            "/xl/workbook.xml",
            "/xl/_rels/workbook.xml.rels",
            "/xl/worksheets/sheet1.xml"
        ]
    );
    assert_eq!(
        output.part("/xl/workbook.xml").unwrap(),
        format!(
            r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/></sheets><calcPr fullCalcOnLoad="1"/></workbook>"#
        )
    );
    let (_, result) = apply(incomplete(true), |edit| {
        edit.recalculate_on_load();
        edit.delete_sheet("Beta").unwrap();
    });
    assert!(
        matches!(result, Err(WriteError::GraphIncomplete)),
        "{result:?}"
    );
}

#[test]
fn without_recalculate_on_load_the_calc_chain_part_stays_and_the_workbook_part_is_not_written() {
    let output = applied(with_chain(""), |edit| edit.move_sheet("Beta", 1).unwrap());
    assert_eq!(output.names(), names_with_chain());
    assert!(output.holds(&workbook("")));
    assert_eq!(
        output.content_types(),
        format!(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{RELS_MEDIA}"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{BOOK_MEDIA}"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{SHEET_MEDIA}"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="{SHEET_MEDIA}"/><Override PartName="/xl/calcChain.xml" ContentType="{CHAIN_MEDIA}"/></Types>"#
        )
    );
}

#[test]
fn a_workbook_with_a_relationship_to_a_calc_chain_part_the_package_lacks_is_not_opened() {
    let mut package = package_raw(&workbook(""), &rels(&chain_rel()), 2, &[], "");
    let mut diagnostics = Diagnostics::new();
    let edit = StructureEdit::open(&mut package, &WriteLimits::default(), &mut diagnostics);
    assert!(edit.unwrap().is_none());
    assert!(diagnostics.records().is_empty());
}
