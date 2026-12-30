//! `remove_data_validations`: the rules it removes whole, what stays in the
//! part, and what is refused.

use super::validations::{add, plain};
use super::validations_x14::{ext, item, list};
use super::{r, run, sheet, text};
use crate::sheet::{SheetEdit, SheetError};

/// A part with a plain rule for each of `plain_cells`, an x14 rule for each of
/// `extension_cells`, and nothing else.
fn part(plain_cells: &[&str], extension_cells: &[&str]) -> String {
    let mut body = "<sheetData/>".to_owned();
    if !plain_cells.is_empty() {
        let items: String = plain_cells.iter().map(|cells| plain(cells, "1")).collect();
        body.push_str(&format!(
            r#"<dataValidations count="{}">{items}</dataValidations>"#,
            plain_cells.len()
        ));
    }
    if !extension_cells.is_empty() {
        let items: String = extension_cells
            .iter()
            .map(|cells| item(cells, "S!A1"))
            .collect();
        body.push_str(&format!(
            "<extLst>{}</extLst>",
            ext(&list(extension_cells.len(), &items))
        ));
    }
    sheet(&body)
}

fn remove(edit: &mut SheetEdit, range: &str) -> Result<(), SheetError> {
    edit.remove_data_validations(r(range))
}

#[test]
fn a_rule_inside_the_range_is_left_out_and_the_others_stay() {
    let got = text(&part(&["A1", "B2:C3", "E1"], &[]), |edit| {
        remove(edit, "B1:D9").unwrap();
    });
    assert_eq!(got, part(&["A1", "E1"], &[]));
}

#[test]
fn a_list_left_with_no_rule_is_not_written() {
    let xml = sheet(&format!(
        r#"<sheetData/><dataValidations count="1" disablePrompts="1"><!--c-->{}<other/></dataValidations><pageMargins/>"#,
        plain("A1", "1")
    ));
    let got = text(&xml, |edit| remove(edit, "A1").unwrap());
    assert_eq!(got, sheet("<sheetData/><pageMargins/>"));
    let got = text(&part(&[], &["A1"]), |edit| remove(edit, "A1").unwrap());
    assert_eq!(got, sheet("<sheetData/>"));
    let got = text(&part(&["B1"], &["A1"]), |edit| {
        remove(edit, "A1:B9").unwrap()
    });
    assert_eq!(got, sheet("<sheetData/>"));
}

#[test]
fn another_ext_keeps_the_extlst_and_another_element_keeps_the_ext() {
    let other = r#"<ext uri="{other}"><a/></ext>"#;
    let ours = ext(&list(1, &item("A1", "S!A1")));
    let xml = sheet(&format!("<sheetData/><extLst>{other}{ours}</extLst>"));
    let got = text(&xml, |edit| remove(edit, "A1").unwrap());
    assert_eq!(got, sheet(&format!("<sheetData/><extLst>{other}</extLst>")));
    let with_other = ext(&format!("<other/>{}", list(1, &item("A1", "S!A1"))));
    let xml = sheet(&format!("<sheetData/><extLst>{with_other}</extLst>"));
    let got = text(&xml, |edit| remove(edit, "A1").unwrap());
    let empty = ext("<other/>");
    assert_eq!(got, sheet(&format!("<sheetData/><extLst>{empty}</extLst>")));
}

#[test]
fn a_rule_with_several_ranges_is_removed_when_all_of_them_are_inside() {
    let got = text(&part(&["A1 C3:D4", "F1"], &["H1 H9", "J1"]), |edit| {
        remove(edit, "A1:H9").unwrap();
    });
    assert_eq!(got, part(&[], &["J1"]));
}

#[test]
fn a_range_removes_the_rules_of_both_lists() {
    let got = text(&part(&["A1", "B9"], &["B1", "C9"]), |edit| {
        remove(edit, "A1:B1").unwrap();
    });
    assert_eq!(got, part(&["B9"], &["C9"]));
}

#[test]
fn a_rule_that_is_partly_inside_is_refused_and_changes_nothing() {
    let xml = part(&["A1:B2", "D1 F3"], &["H1:I2 K5", "M1"]);
    for (range, rule) in [
        ("A1", "A1:B2"),
        ("B2:C3", "A1:B2"),
        // One range of the two is inside.
        ("D1", "D1:F3"),
        ("H1:J3", "H1:K5"),
        // The first rule in the part is inside; the second is not.
        ("A1:D3", "D1:F3"),
    ] {
        let output = run(&xml, |edit| {
            let error = remove(edit, range).unwrap_err();
            assert_eq!(
                error,
                SheetError::RulePartlyInRange {
                    range: r(range),
                    rule: r(rule)
                },
                "{range}"
            );
            assert_eq!(
                error.to_string(),
                format!("only part of the rule of {} is in {}", r(rule), r(range))
            );
        });
        assert!(output.holds(&xml), "{range}");
    }
}

#[test]
fn a_rule_of_the_x14_list_partly_inside_keeps_the_rules_of_the_sheet_that_are_inside() {
    let xml = part(&["A1"], &["B1:C1"]);
    let output = run(&xml, |edit| {
        assert_eq!(
            remove(edit, "A1:B1"),
            Err(SheetError::RulePartlyInRange {
                range: r("A1:B1"),
                rule: r("B1:C1")
            })
        );
    });
    assert!(output.holds(&xml));
}

#[test]
fn a_range_with_no_rule_is_refused() {
    let xml = part(&["A1"], &["B1"]);
    let output = run(&xml, |edit| {
        let error = remove(edit, "C1:D9").unwrap_err();
        assert_eq!(
            error,
            SheetError::DataValidationMissing { range: r("C1:D9") }
        );
        assert_eq!(error.to_string(), "no data validation is in C1:D9");
    });
    assert!(output.holds(&xml));
    let output = run(&sheet("<sheetData/>"), |edit| {
        assert!(remove(edit, "A1").is_err());
    });
    assert!(output.holds(&sheet("<sheetData/>")));
}

#[test]
fn a_rule_added_is_removed_and_then_the_part_is_as_it_was() {
    for xml in [sheet("<sheetData/>"), part(&["Z1"], &["Z2"])] {
        let output = run(&xml, |edit| {
            add(edit, "A1", "1").unwrap();
            add(edit, "B1", "S!A1").unwrap();
            remove(edit, "A1:B1").unwrap();
            assert!(remove(edit, "A1:B1").is_err());
        });
        assert!(output.holds(&xml), "{xml}");
    }
}

#[test]
fn removing_one_of_the_rules_added_writes_the_others() {
    let got = text(&part(&["Z1"], &["Z2"]), |edit| {
        add(edit, "A1", "1").unwrap();
        add(edit, "A2", "2").unwrap();
        add(edit, "A3", "S!A1").unwrap();
        add(edit, "A4", "S!A2").unwrap();
        remove(edit, "A1").unwrap();
        remove(edit, "A3").unwrap();
    });
    let plain_items = [plain("Z1", "1"), plain("A2", "2")].concat();
    let items = [item("Z2", "S!A1"), item("A4", "S!A2")].concat();
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="2">{plain_items}</dataValidations><extLst>{}</extLst>"#,
        ext(&list(2, &items))
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_rule_can_be_added_over_the_cells_of_a_removed_rule_of_the_part() {
    let got = text(&part(&["A1:B2"], &[]), |edit| {
        assert!(add(edit, "A1", "1").is_err());
        remove(edit, "A1:B2").unwrap();
        add(edit, "A1", "2").unwrap();
    });
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="1">{}</dataValidations>"#,
        plain("A1", "2")
    ));
    assert_eq!(got, expected);
}

#[test]
fn an_ext_of_another_uri_is_not_read() {
    let ours = list(1, &item("A1", "S!A1"));
    let other = format!(
        r#"<ext uri="{{other}}" {}>{ours}</ext>"#,
        &super::validations_x14::decl()[1..]
    );
    let xml = sheet(&format!("<sheetData/><extLst>{other}</extLst>"));
    let output = run(&xml, |edit| {
        assert!(remove(edit, "A1").is_err());
    });
    assert!(output.holds(&xml));
}

#[test]
fn a_rule_can_be_added_over_the_cells_of_an_added_rule_that_was_removed() {
    let got = text(&sheet("<sheetData/>"), |edit| {
        add(edit, "A1", "1").unwrap();
        add(edit, "B1", "S!A1").unwrap();
        remove(edit, "A1:B1").unwrap();
        add(edit, "A1", "2").unwrap();
        add(edit, "B1", "S!A2").unwrap();
    });
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="1">{}</dataValidations><extLst>{}</extLst>"#,
        plain("A1", "2"),
        ext(&list(1, &item("B1", "S!A2")))
    ));
    assert_eq!(got, expected);
}

#[test]
fn rules_with_no_range_between_the_others_keep_their_places() {
    let unread = r#"<dataValidation sqref="bogus"/>"#;
    let none = "<dataValidation/>";
    let rules = [
        unread.to_owned(),
        plain("A1", "1"),
        none.to_owned(),
        plain("B1", "2"),
        unread.to_owned(),
        plain("C1", "3"),
    ];
    let xml = sheet(&format!(
        r#"<sheetData/><dataValidations count="6">{}</dataValidations>"#,
        rules.concat()
    ));
    let got = text(&xml, |edit| {
        remove(edit, "B1").unwrap();
        add(edit, "D1", "4").unwrap();
        remove(edit, "C1").unwrap();
    });
    let kept = [
        unread.to_owned(),
        plain("A1", "1"),
        none.to_owned(),
        unread.to_owned(),
        plain("D1", "4"),
    ]
    .concat();
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="5">{kept}</dataValidations>"#
    ));
    assert_eq!(got, expected);
}

#[test]
fn an_element_of_the_list_that_is_not_a_rule_takes_no_place_and_is_kept() {
    let other = r#"<a sqref="C1"/>"#;
    let xml = sheet(&format!(
        r#"<sheetData/><dataValidations count="2">{}{other}{}</dataValidations>"#,
        plain("A1", "1"),
        plain("B1", "2")
    ));
    let got = text(&xml, |edit| remove(edit, "B1").unwrap());
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="1">{}{other}</dataValidations>"#,
        plain("A1", "1")
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_rule_in_an_element_of_the_ext_that_is_not_the_list_is_not_read() {
    let element = format!("<x14:other>{}</x14:other>", item("A1", "S!A1"));
    let xml = sheet(&format!("<sheetData/><extLst>{}</extLst>", ext(&element)));
    let output = run(&xml, |edit| {
        assert!(remove(edit, "A1").is_err());
    });
    assert!(output.holds(&xml));
}

#[test]
fn an_element_of_the_x14_list_that_is_not_a_rule_takes_no_place_and_is_kept() {
    let other = r#"<x14:a></x14:a>"#;
    let rules = format!("{}{other}{}", item("A1", "S!A1"), item("B1", "S!A2"));
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(2, &rules))
    ));
    let got = text(&xml, |edit| remove(edit, "B1").unwrap());
    let left = format!("{}{other}", item("A1", "S!A1"));
    let expected = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(1, &left))
    ));
    assert_eq!(got, expected);
}

#[test]
fn elements_after_the_extlst_are_not_read_as_its_lists() {
    let after = format!(
        r#"<a {}><b>{}</b></a>"#,
        &super::validations_x14::decl()[1..],
        list(1, &item("A1", "S!A1"))
    );
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>{after}",
        ext(&list(1, &item("C1", "S!A1")))
    ));
    let output = run(&xml, |edit| {
        assert!(remove(edit, "A1").is_err());
    });
    assert!(output.holds(&xml));
}

#[test]
fn a_datavalidation_in_another_child_of_the_root_is_not_a_rule() {
    let xml = sheet(r#"<sheetData/><a><dataValidation sqref="A1"/></a>"#);
    let output = run(&xml, |edit| {
        assert!(remove(edit, "A1").is_err());
    });
    assert!(output.holds(&xml));
}
