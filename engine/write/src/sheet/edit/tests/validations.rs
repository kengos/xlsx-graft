//! `add_data_validation` for rules of SpreadsheetML itself: where the
//! `dataValidations` is written, what of the part's list stays, and what is
//! refused. The rules of the x14 extension are in `validations_x14`, the
//! removals in `validations_remove`, the limits in `validations_limits`.

use super::{NS, STRICT_NS, part, r, run, sheet, text, zip};
use crate::error::WriteError;
use crate::sheet::{
    DataValidation, ListSource, SheetEdit, SheetError, Sqref, ValidationKind, ValidationRule,
};
use xlsx_graft_cell::DateSystem;
use xlsx_graft_spool::{MemorySpools, Spool, SpoolFactory};

/// The custom rule of `formula` over the ranges of `cells`, separated by
/// spaces. A formula that names a sheet (`S!A1`) makes a rule of the x14
/// extension.
pub(super) fn rule(cells: &str, formula: &str) -> DataValidation {
    let ranges = cells.split(' ').map(r).collect();
    let stated = ValidationRule {
        sqref: Sqref::new(ranges).unwrap(),
        kind: ValidationKind::Custom(formula.to_owned()),
        allow_blank: false,
        prompt: None,
        alert: None,
    };
    DataValidation::new(&stated, "Alpha", DateSystem::Base1900).unwrap()
}

/// Adds the rule of [`rule`] to `edit`.
pub(super) fn add(edit: &mut SheetEdit, cells: &str, formula: &str) -> Result<(), WriteError> {
    edit.add_data_validation(&rule(cells, formula), &mut MemorySpools)
}

/// The `dataValidation` of [`rule`] with a formula that names no sheet.
pub(super) fn plain(cells: &str, formula: &str) -> String {
    format!(
        r#"<dataValidation type="custom" sqref="{cells}"><formula1>{formula}</formula1></dataValidation>"#
    )
}

/// The sheet error of a call that must be refused.
pub(super) fn sheet_error(result: Result<(), WriteError>) -> SheetError {
    match result {
        Err(WriteError::Sheet(error)) => error,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_part_with_no_datavalidations_gets_one_where_the_schema_puts_it() {
    let xml = sheet(
        r#"<sheetData/><conditionalFormatting sqref="A1"/><hyperlinks><hyperlink ref="A1"/></hyperlinks>"#,
    );
    let got = text(&xml, |edit| {
        add(edit, "B2:B9", "1").unwrap();
        add(edit, "D1 E1", "2").unwrap();
    });
    let expected = sheet(&format!(
        r#"<sheetData/><conditionalFormatting sqref="A1"/><dataValidations count="2">{}{}</dataValidations><hyperlinks><hyperlink ref="A1"/></hyperlinks>"#,
        plain("B2:B9", "1"),
        plain("D1 E1", "2")
    ));
    assert_eq!(got, expected);
}

#[test]
fn an_empty_datavalidations_is_filled() {
    for empty in [
        "<dataValidations/>",
        r#"<dataValidations count="0"/>"#,
        "<dataValidations></dataValidations>",
    ] {
        let got = text(
            &sheet(&format!("<sheetData/>{empty}<pageMargins/>")),
            |edit| {
                add(edit, "A1", "1").unwrap();
            },
        );
        let expected = sheet(&format!(
            r#"<sheetData/><dataValidations count="1">{}</dataValidations><pageMargins/>"#,
            plain("A1", "1")
        ));
        assert_eq!(got, expected, "{empty}");
    }
}

#[test]
fn a_rule_is_added_at_the_end_and_counted_keeping_the_attributes_and_unknown_elements() {
    let old = r#"<dataValidation type="whole" sqref="C3" x:y="z" xmlns:x="urn:x"><formula1>5</formula1></dataValidation>"#;
    let xml = sheet(&format!(
        r#"<sheetData/><dataValidations disablePrompts="1" count="9" xWindow="5">{old}<other><a/></other><!--c--></dataValidations>"#
    ));
    let got = text(&xml, |edit| add(edit, "A1", "1").unwrap());
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations disablePrompts="1" count="2" xWindow="5">{old}<other><a/></other><!--c-->{}</dataValidations>"#,
        plain("A1", "1")
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_prefixed_root_gives_the_new_elements_its_prefix() {
    let xml = format!(r#"<s:worksheet xmlns:s="{NS}"><s:sheetData/></s:worksheet>"#);
    let got = text(&xml, |edit| add(edit, "A1", "1").unwrap());
    let expected = format!(
        r#"<s:worksheet xmlns:s="{NS}"><s:sheetData/><s:dataValidations count="1"><s:dataValidation type="custom" sqref="A1"><s:formula1>1</s:formula1></s:dataValidation></s:dataValidations></s:worksheet>"#
    );
    assert_eq!(got, expected);
}

#[test]
fn a_strict_part_is_written_the_same_way() {
    let xml = format!(r#"<worksheet xmlns="{STRICT_NS}"><sheetData/></worksheet>"#);
    let got = text(&xml, |edit| add(edit, "A1", "1").unwrap());
    let expected = format!(
        r#"<worksheet xmlns="{STRICT_NS}"><sheetData/><dataValidations count="1">{}</dataValidations></worksheet>"#,
        plain("A1", "1")
    );
    assert_eq!(got, expected);
}

#[test]
fn a_list_of_values_is_written_as_its_element() {
    let stated = ValidationRule {
        sqref: Sqref::from(r("A1")),
        kind: ValidationKind::List {
            source: ListSource::Values(vec!["a".to_owned(), "b".to_owned()]),
            dropdown: true,
        },
        allow_blank: true,
        prompt: None,
        alert: None,
    };
    let validation = DataValidation::new(&stated, "Alpha", DateSystem::Base1900).unwrap();
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.add_data_validation(&validation, &mut MemorySpools)
            .unwrap();
    });
    let expected = sheet(
        r#"<sheetData/><dataValidations count="1"><dataValidation type="list" allowBlank="1" sqref="A1"><formula1>"a,b"</formula1></dataValidation></dataValidations>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_rule_that_shares_a_cell_with_a_rule_of_either_list_is_refused_and_changes_nothing() {
    let part = format!(
        r#"<sheetData/><dataValidations count="2">{}{}</dataValidations>{}"#,
        plain("A1:B2", "1"),
        // Two rules of the part that share a cell are not looked at.
        plain("B2:C3", "2"),
        r#"<extLst><ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidations count="1"><x14:dataValidation type="custom"><x14:formula1><xm:f>S!A1</xm:f></x14:formula1><xm:sqref>E1:F2</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>"#
    );
    let xml = sheet(&part);
    let output = run(&xml, |edit| {
        for (cells, formula, other) in [
            ("A1", "1", "A1:B2"),
            ("C3", "S!A1", "B2:C3"),
            ("F2:G3", "1", "E1:F2"),
            ("Z1 E1", "S!A1", "E1:F2"),
        ] {
            let error = sheet_error(add(edit, cells, formula));
            let range = r(cells.split(' ').next_back().unwrap());
            assert_eq!(
                error,
                SheetError::DataValidationOverlap {
                    range,
                    other: r(other)
                },
                "{cells}"
            );
            assert_eq!(
                error.to_string(),
                format!(
                    "the data validation of {range} overlaps the one of {}",
                    r(other)
                )
            );
        }
    });
    assert_eq!(output.sheet(), xml);
    assert!(output.holds(&xml));
}

#[test]
fn a_rule_that_shares_a_cell_with_one_added_before_is_refused() {
    let got = text(&sheet("<sheetData/>"), |edit| {
        add(edit, "A1:B2", "1").unwrap();
        add(edit, "E1:F2", "S!A1").unwrap();
        for (cells, formula, other) in [
            ("B2:C3", "1", "A1:B2"),
            ("A1", "S!A1", "A1:B2"),
            ("F2", "1", "E1:F2"),
            ("E1", "S!A2", "E1:F2"),
        ] {
            assert_eq!(
                sheet_error(add(edit, cells, formula)),
                SheetError::DataValidationOverlap {
                    range: r(cells),
                    other: r(other)
                },
                "{cells}"
            );
        }
        // The ranges of one rule may share cells; ranges side by side share no
        // cell.
        add(edit, "H1:I2 I2:J3", "2").unwrap();
        add(edit, "C1", "3").unwrap();
    });
    let added = [
        plain("A1:B2", "1"),
        plain("H1:I2 I2:J3", "2"),
        plain("C1", "3"),
    ]
    .concat();
    let extension = super::validations_x14::item("E1:F2", "S!A1");
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="3">{added}</dataValidations><extLst>{}</extLst>"#,
        super::validations_x14::ext(&super::validations_x14::list(1, &extension))
    ));
    assert_eq!(got, expected);
}

/// A factory that makes no spool.
struct NoSpools;

impl SpoolFactory for NoSpools {
    fn create(&mut self) -> std::io::Result<Box<dyn Spool>> {
        Err(std::io::Error::other("no space for a spool"))
    }
}

#[test]
fn a_rule_whose_spool_cannot_be_made_is_not_added() {
    let element = plain("A1", "1").len() as u64;
    let xml = sheet("<sheetData/>");
    let limits = crate::WriteLimits {
        part_spill_bytes: element,
        ..crate::WriteLimits::default()
    };
    let mut package = super::package(zip(&[&xml], &[]));
    let mut diagnostics = xlsx_graft_diagnostics::Diagnostics::new();
    let mut edit = SheetEdit::open(&mut package, &part(super::SHEET), &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    add(&mut edit, "A1", "1").unwrap();
    let again = edit.add_data_validation(&rule("B1", "1"), &mut NoSpools);
    assert!(matches!(again, Err(WriteError::Spool(_))), "{again:?}");
    // The second call fails for the spool, not for an overlap: the rule was
    // not added.
    let same = edit.add_data_validation(&rule("B1", "1"), &mut NoSpools);
    assert!(matches!(same, Err(WriteError::Spool(_))), "{same:?}");
    let mut package = crate::PackageEdit::new(package);
    edit.apply(&mut package).unwrap();
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="1">{}</dataValidations>"#,
        plain("A1", "1")
    ));
    assert_eq!(super::finish(package).sheet(), expected);
}

#[test]
fn rules_held_in_a_spool_are_written_as_rules_held_in_memory() {
    let xml = sheet("<sheetData/>");
    let mut package = super::package(zip(&[&xml], &[]));
    let limits = crate::WriteLimits {
        part_spill_bytes: 0,
        ..crate::WriteLimits::default()
    };
    let mut diagnostics = xlsx_graft_diagnostics::Diagnostics::new();
    let mut edit = SheetEdit::open(&mut package, &part(super::SHEET), &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut spools = MemorySpools;
    let mut expected = String::new();
    // More than the 8 KiB read back at once.
    for row in 1..=200 {
        let cells = format!("A{row}");
        edit.add_data_validation(&rule(&cells, "1"), &mut spools)
            .unwrap();
        expected.push_str(&plain(&cells, "1"));
    }
    let mut package = crate::PackageEdit::new(package);
    edit.apply(&mut package).unwrap();
    let got = super::finish(package).sheet();
    assert_eq!(
        got,
        sheet(&format!(
            r#"<sheetData/><dataValidations count="200">{expected}</dataValidations>"#
        ))
    );
}

#[test]
fn a_second_datavalidations_or_a_wrapped_one_is_refused_when_a_rule_is_added() {
    let list = r#"<dataValidations count="1"><dataValidation sqref="C1"/></dataValidations>"#;
    let second = sheet(&format!("<sheetData/>{list}{list}"));
    let offset = second.rfind("<dataValidations").unwrap();
    let got = super::refusal(&second, |edit| add(edit, "A1", "1").unwrap());
    assert_eq!(
        got,
        format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: dataValidations) {}",
            super::SHEET
        )
    );
    let wrapped = sheet(&format!(
        r#"<sheetData/><mc:AlternateContent {}><mc:Choice Requires="x">{list}</mc:Choice></mc:AlternateContent>"#,
        super::wrapped::MC
    ));
    let offset = wrapped.find("<mc:AlternateContent").unwrap();
    let got = super::refusal(&wrapped, |edit| add(edit, "A1", "1").unwrap());
    assert_eq!(
        got,
        format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: dataValidations) {}",
            super::SHEET
        )
    );
}

#[test]
fn a_second_datavalidations_is_kept_when_no_call_changes_the_part() {
    let list = r#"<dataValidations count="1"><dataValidation sqref="C1"/></dataValidations>"#;
    let xml = sheet(&format!("<sheetData/>{list}{list}"));
    let output = run(&xml, |_| {});
    assert_eq!(output.sheet(), xml);
}
