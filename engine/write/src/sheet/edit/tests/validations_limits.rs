//! The data validations of a part that is hostile or at a limit: the `sqref`s
//! read and not read, the most rules of a list and the most ranges, and the
//! failures of the spool.

use super::validations::{add, plain, sheet_error};
use super::validations_x14::{XM, ext, item, list};
use super::{open, part, r, run, sheet, text, zip};
use crate::error::WriteError;
use crate::sheet::{SheetEdit, SheetError};
use crate::tests::Unreadables;

/// The range of the rule of the part that overlaps a rule added over `cells`.
fn found(xml: &str, cells: &str) -> Option<crate::sheet::CellRange> {
    let mut edit = open(xml);
    match add(&mut edit, cells, "1") {
        Ok(()) => None,
        Err(WriteError::Sheet(SheetError::DataValidationOverlap { other, .. })) => Some(other),
        Err(error) => panic!("{error:?}"),
    }
}

/// A part whose `dataValidations` has one rule of `sqref`.
fn with_sqref(sqref: &str) -> String {
    sheet(&format!(
        r#"<sheetData/><dataValidations count="1"><dataValidation sqref="{sqref}"/></dataValidations>"#
    ))
}

/// A part whose x14 list has one rule with `body` in place of its `xm:sqref`.
fn with_body(body: &str) -> String {
    let rule = format!("<x14:dataValidation>{body}</x14:dataValidation>");
    sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(1, &rule))
    ))
}

#[test]
fn the_ranges_of_an_sqref_are_split_at_xml_white_space() {
    for sqref in [
        "A1 C3:D4",
        "A1\tC3:D4",
        "A1&#10;C3:D4",
        "A1&#13;C3:D4",
        "  A1  C3:D4  ",
    ] {
        let xml = with_sqref(sqref);
        assert_eq!(found(&xml, "D4"), Some(r("C3:D4")), "{sqref:?}");
        assert_eq!(found(&xml, "A1"), Some(r("A1")), "{sqref:?}");
    }
}

#[test]
fn the_text_of_an_xm_sqref_is_read_across_comments_cdata_and_references() {
    for body in [
        "<xm:sqref>A1:B2</xm:sqref>",
        "<xm:sqref>A1<!--c-->:B2</xm:sqref>",
        "<xm:sqref><![CDATA[A1]]>:B2</xm:sqref>",
        "<xm:sqref>&#65;1:B&#x32;</xm:sqref>",
        "<xm:sqref>A1:B2<a>C9</a></xm:sqref>",
    ] {
        let xml = with_body(body);
        assert_eq!(found(&xml, "B2"), Some(r("A1:B2")), "{body}");
        assert_eq!(found(&xml, "C9"), None, "{body}");
    }
}

#[test]
fn two_xm_sqrefs_of_one_rule_are_two_ranges_and_a_rule_with_none_has_no_range() {
    let xml = with_body("<xm:sqref>A1</xm:sqref><xm:sqref>B2</xm:sqref>");
    assert_eq!(found(&xml, "A1"), Some(r("A1")));
    assert_eq!(found(&xml, "B2"), Some(r("B2")));
    for body in ["", "<xm:sqref/>", "<xm:sqref></xm:sqref>"] {
        assert_eq!(found(&with_body(body), "A1"), None, "{body}");
    }
    let empty = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(1, "<x14:dataValidation/>"))
    ));
    assert_eq!(found(&empty, "A1"), None);
}

#[test]
fn a_rule_whose_sqref_cannot_be_read_is_not_looked_at_and_is_counted_and_written() {
    let long = "A".repeat(100);
    for sqref in [
        "bogus",
        "A1 bogus",
        "A1:",
        "A0",
        &long,
        // A range whose text is 33 bytes, one past those held.
        "A00000000000000000000000000000001",
        "",
    ] {
        let xml = with_sqref(sqref);
        assert_eq!(found(&xml, "A1"), None, "{sqref:?}");
        let got = text(&xml, |edit| {
            add(edit, "A1", "1").unwrap();
            assert!(matches!(
                edit.remove_data_validations(r("B1:B9")),
                Err(SheetError::DataValidationMissing { .. })
            ));
        });
        let expected = sheet(&format!(
            r#"<sheetData/><dataValidations count="2"><dataValidation sqref="{sqref}"/>{}</dataValidations>"#,
            plain("A1", "1")
        ));
        assert_eq!(got, expected, "{sqref:?}");
    }
}

#[test]
fn a_rule_with_no_sqref_attribute_and_one_of_another_namespace_are_not_ranges() {
    let xml = sheet(concat!(
        r#"<sheetData/><dataValidations><dataValidation/>"#,
        r#"<x:dataValidation xmlns:x="urn:x" sqref="A1"/><dataValidation sqref="B2"/>"#,
        r#"</dataValidations><other><dataValidations><dataValidation sqref="C3"/></dataValidations></other>"#
    ));
    assert_eq!(found(&xml, "A1"), None);
    assert_eq!(found(&xml, "B2"), Some(r("B2")));
    assert_eq!(found(&xml, "C3"), None);
}

#[test]
fn elements_of_other_namespaces_in_the_extlst_are_not_rules() {
    let other = r#"<o:dataValidation xmlns:o="urn:o"><xm:sqref>A1</xm:sqref></o:dataValidation>"#;
    let main = r#"<dataValidation><xm:sqref>B1</xm:sqref></dataValidation>"#;
    let sqref = r#"<x14:dataValidation><o:sqref xmlns:o="urn:o">C1</o:sqref></x14:dataValidation>"#;
    let real = item("D1", "S!A1");
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(4, &format!("{other}{main}{sqref}{real}")))
    ));
    for cells in ["A1", "B1", "C1"] {
        assert_eq!(found(&xml, cells), None, "{cells}");
    }
    assert_eq!(found(&xml, "D1"), Some(r("D1")));
    // The `ext` of another namespace, and elements nested deeper.
    let deep = "<a>".repeat(50) + &"</a>".repeat(50);
    let wrong = format!(
        r#"<o:ext xmlns:o="urn:o" uri="{}">{}</o:ext><ext uri="{{u}}">{deep}</ext>"#,
        super::validations_x14::URI,
        list(1, &item("A1", "S!A1"))
    );
    let xml = sheet(&format!(
        r#"<sheetData/><extLst xmlns:x14="{}" xmlns:xm="{XM}">{wrong}</extLst>"#,
        super::validations_x14::X14
    ));
    assert_eq!(found(&xml, "A1"), None);
}

/// A part whose `dataValidations` has `ranges` ranges of one cell, 8,192 to a
/// rule.
fn many(ranges: usize) -> String {
    let cells: Vec<String> = (0..ranges)
        .map(|n| {
            let column = char::from(b'A' + u8::try_from(n % 16).unwrap());
            format!("{column}{}", n / 16 + 1)
        })
        .collect();
    let rules: String = cells
        .chunks(8_192)
        .map(|held| format!(r#"<dataValidation sqref="{}"/>"#, held.join(" ")))
        .collect();
    sheet(&format!(
        "<sheetData/><dataValidations>{rules}</dataValidations>"
    ))
}

/// The error of adding a rule over `cells` to `edit`.
fn refused(edit: &mut SheetEdit, cells: &str) -> SheetError {
    sheet_error(add(edit, cells, "1"))
}

const TOO_MANY: SheetError = SheetError::RuleRangesTooMany { limit: 262_144 };

/// Compares two parts too large to print.
fn same(got: &str, expected: &str) {
    assert!(got == expected, "the parts differ");
}

#[test]
fn a_list_holds_262144_ranges_of_the_part_and_those_added() {
    let xml = many(262_143);
    let got = text(&xml, |edit| {
        assert_eq!(refused(edit, "Z1 Z2"), TOO_MANY);
        add(edit, "Z1", "1").unwrap();
        assert_eq!(refused(edit, "Z2"), TOO_MANY);
        // The list of the extension has its own limit.
        add(edit, "Z2", "S!A1").unwrap();
    });
    let added = format!("{}</dataValidations>", plain("Z1", "1"));
    let extension = format!("<extLst>{}</extLst>", ext(&list(1, &item("Z2", "S!A1"))));
    let expected = xml
        .replace("<dataValidations>", r#"<dataValidations count="33">"#)
        .replace("</dataValidations>", &format!("{added}{extension}"));
    same(&got, &expected);
    let got = text(&many(262_144), |edit| {
        assert_eq!(refused(edit, "Z1"), TOO_MANY);
        edit.remove_data_validations(r("A1:P16384")).unwrap();
    });
    assert_eq!(got, sheet("<sheetData/>"));
}

#[test]
fn a_part_with_more_ranges_than_are_held_refuses_to_add_and_to_remove_rules() {
    let xml = many(262_145);
    let output = run(&xml, |edit| {
        assert_eq!(refused(edit, "Z1"), TOO_MANY);
        assert_eq!(sheet_error(add(edit, "Z1", "S!A1")), TOO_MANY);
        assert_eq!(edit.remove_data_validations(r("A1")), Err(TOO_MANY));
    });
    assert!(output.holds(&xml));
    // Other edits are made.
    let got = text(&xml, |edit| edit.merge(r("Z1:Z2")).unwrap());
    let merges = r#"<mergeCells count="1"><mergeCell ref="Z1:Z2"/></mergeCells>"#;
    same(
        &got,
        &xml.replace("<sheetData/>", &format!("<sheetData/>{merges}")),
    );
}

#[test]
fn an_x14_list_with_more_ranges_than_are_held_refuses_to_add_and_to_remove_rules() {
    let held = vec!["A1"; 8_192].join(" ");
    let rules = item(&held, "S!A1").repeat(32) + &item("A2", "S!A1");
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(33, &rules))
    ));
    let output = run(&xml, |edit| {
        assert_eq!(refused(edit, "Z1"), TOO_MANY);
        assert_eq!(sheet_error(add(edit, "Z1", "S!A1")), TOO_MANY);
        assert_eq!(edit.remove_data_validations(r("A1")), Err(TOO_MANY));
    });
    assert!(output.holds(&xml));
}

#[test]
fn a_list_holds_65534_rules_the_part_s_and_those_added() {
    let element = |row: u32| format!(r#"<dataValidation sqref="A{row}"/>"#);
    let rules: String = (1..=65_533).map(element).collect();
    let xml = sheet(&format!(
        "<sheetData/><dataValidations>{rules}</dataValidations>"
    ));
    let got = text(&xml, |edit| {
        add(edit, "B1", "1").unwrap();
        let too_many = add(edit, "B2", "1");
        assert!(matches!(
            too_many,
            Err(WriteError::TooManyDataValidations { limit: 65_534 })
        ));
        // The list of the extension has its own count, and a removal frees one.
        add(edit, "B2", "S!A1").unwrap();
        edit.remove_data_validations(r("A1")).unwrap();
        add(edit, "B3", "1").unwrap();
        assert!(add(edit, "B4", "1").is_err());
    });
    let kept: String = (2..=65_533).map(element).collect();
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="65534">{kept}{}{}</dataValidations><extLst>{}</extLst>"#,
        plain("B1", "1"),
        plain("B3", "1"),
        ext(&list(1, &item("B2", "S!A1")))
    ));
    same(&got, &expected);
}

#[test]
fn a_spool_that_cannot_be_read_is_a_spool_error_when_the_part_is_written() {
    for formula in ["1", "S!A1"] {
        let xml = sheet("<sheetData/>");
        let limits = crate::WriteLimits {
            part_spill_bytes: 0,
            ..crate::WriteLimits::default()
        };
        let mut package = super::package(zip(&[&xml], &[]));
        let mut diagnostics = xlsx_graft_diagnostics::Diagnostics::new();
        let mut edit =
            SheetEdit::open(&mut package, &part(super::SHEET), &limits, &mut diagnostics)
                .unwrap()
                .unwrap();
        let mut spools = Unreadables;
        // More than the 8 KiB write buffer, so bytes reach the spool.
        for row in 1..=200 {
            let rule = super::validations::rule(&format!("A{row}"), formula);
            edit.add_data_validation(&rule, &mut spools).unwrap();
        }
        let mut package = crate::PackageEdit::new(package);
        edit.apply(&mut package).unwrap();
        let result = package.finish(
            crate::tests::Sink::default(),
            &mut xlsx_graft_spool::MemorySpools,
            &limits,
            &mut diagnostics,
        );
        assert!(
            matches!(result.err(), Some(WriteError::Spool(_))),
            "{formula}"
        );
    }
}

#[test]
fn a_range_written_in_32_bytes_is_read() {
    let xml = with_sqref("A0000000000000000000000000000001");
    assert_eq!(found(&xml, "A1"), Some(r("A1")));
}
