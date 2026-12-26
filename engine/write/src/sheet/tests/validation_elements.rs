//! The `dataValidation` element `DataValidation::write` writes for each kind
//! of rule, in SpreadsheetML itself and in the x14 extension.

use super::{range, written};
use crate::sheet::{
    Alert, AlertStyle, Bound, Comparison, DataValidation, ListSource, Prompt, Sqref,
    ValidationKind, ValidationRule,
};
use xlsx_graft_cell::{Date, DateSystem, DateTime, Time};

/// A rule of `A1` with `kind`, nothing else set.
pub(super) fn rule(kind: ValidationKind) -> ValidationRule {
    ValidationRule {
        sqref: Sqref::from(range("A1")),
        kind,
        allow_blank: false,
        prompt: None,
        alert: None,
    }
}

/// `rule` as a rule of the sheet `Orders` in the 1900 date system.
pub(super) fn made(rule: &ValidationRule) -> DataValidation {
    DataValidation::new(rule, "Orders", DateSystem::Compatibility1900).unwrap()
}

/// The element of a rule of `A1` with `kind`, with no prefix.
fn element(kind: ValidationKind) -> String {
    let validation = made(&rule(kind));
    written(|out| validation.write(out, ""))
}

fn formula(text: &str) -> Bound {
    Bound::Formula(text.to_owned())
}

fn date(text: &str) -> Bound {
    Bound::Date(Date::from_iso(text).unwrap())
}

fn time(text: &str) -> Bound {
    Bound::Time(Time::from_iso(text).unwrap())
}

fn date_time(text: &str) -> Bound {
    Bound::DateTime(DateTime::from_iso(text).unwrap())
}

fn between(min: Bound, max: Bound) -> Comparison {
    Comparison::Between { min, max }
}

fn list(values: &[&str], dropdown: bool) -> ValidationKind {
    let values = values.iter().map(|&value| value.to_owned()).collect();
    ValidationKind::List {
        source: ListSource::Values(values),
        dropdown,
    }
}

fn list_of(formula: &str, dropdown: bool) -> ValidationKind {
    ValidationKind::List {
        source: ListSource::Formula(formula.to_owned()),
        dropdown,
    }
}

#[test]
fn every_attribute_is_written_in_the_order_of_the_schema() {
    let validation = made(&ValidationRule {
        sqref: Sqref::new(vec![range("A2:A100"), range("C3")]).unwrap(),
        kind: ValidationKind::Whole(Comparison::GreaterThan(Bound::Integer(1))),
        allow_blank: true,
        prompt: Some(Prompt {
            title: Some("P".to_owned()),
            message: "M".to_owned(),
        }),
        alert: Some(Alert {
            style: AlertStyle::Warning,
            title: Some("T".to_owned()),
            message: Some("E".to_owned()),
        }),
    });
    assert!(!validation.is_extension());
    assert_eq!(validation.sqref().to_string(), "A2:A100 C3");
    assert_eq!(
        written(|out| validation.write(out, "")),
        concat!(
            r#"<dataValidation type="whole" errorStyle="warning" operator="greaterThan" "#,
            r#"allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="T" "#,
            r#"error="E" promptTitle="P" prompt="M" sqref="A2:A100 C3">"#,
            r#"<formula1>1</formula1></dataValidation>"#
        )
    );
}

#[test]
fn a_prompt_and_an_alert_without_optional_texts_write_only_what_they_have() {
    let mut stated = rule(ValidationKind::Custom("A1>0".to_owned()));
    stated.prompt = Some(Prompt {
        title: None,
        message: "M".to_owned(),
    });
    stated.alert = Some(Alert {
        style: AlertStyle::Stop,
        title: None,
        message: None,
    });
    let validation = made(&stated);
    assert_eq!(
        written(|out| validation.write(out, "")),
        concat!(
            r#"<dataValidation type="custom" showInputMessage="1" showErrorMessage="1" "#,
            r#"prompt="M" sqref="A1"><formula1>A1&gt;0</formula1></dataValidation>"#
        )
    );
    stated.alert = Some(Alert {
        style: AlertStyle::Information,
        title: None,
        message: None,
    });
    stated.prompt = None;
    let validation = made(&stated);
    assert_eq!(
        written(|out| validation.write(out, "")),
        concat!(
            r#"<dataValidation type="custom" errorStyle="information" showErrorMessage="1" "#,
            r#"sqref="A1"><formula1>A1&gt;0</formula1></dataValidation>"#
        )
    );
}

#[test]
fn each_operator_is_named_and_between_is_left_out() {
    let one = || Bound::Integer(1);
    let two = || Bound::Integer(2);
    let cases = [
        (between(one(), two()), "", true),
        (
            Comparison::NotBetween {
                min: one(),
                max: two(),
            },
            r#" operator="notBetween""#,
            true,
        ),
        (Comparison::Equal(one()), r#" operator="equal""#, false),
        (
            Comparison::NotEqual(one()),
            r#" operator="notEqual""#,
            false,
        ),
        (
            Comparison::LessThan(one()),
            r#" operator="lessThan""#,
            false,
        ),
        (
            Comparison::LessThanOrEqual(one()),
            r#" operator="lessThanOrEqual""#,
            false,
        ),
        (
            Comparison::GreaterThan(one()),
            r#" operator="greaterThan""#,
            false,
        ),
        (
            Comparison::GreaterThanOrEqual(one()),
            r#" operator="greaterThanOrEqual""#,
            false,
        ),
    ];
    for (comparison, operator, second) in cases {
        let formula2 = if second { "<formula2>2</formula2>" } else { "" };
        assert_eq!(
            element(ValidationKind::Whole(comparison)),
            format!(
                r#"<dataValidation type="whole"{operator} sqref="A1"><formula1>1</formula1>{formula2}</dataValidation>"#
            )
        );
    }
}

#[test]
fn each_kind_of_comparison_writes_its_type_and_the_numbers_of_its_bounds() {
    let cases = [
        (
            ValidationKind::Whole(between(Bound::Integer(-5), formula("$B$1"))),
            "whole",
            "-5",
            "$B$1",
        ),
        (
            ValidationKind::Decimal(between(Bound::Integer(1), Bound::Number(1e21))),
            "decimal",
            "1",
            "1E+21",
        ),
        (
            ValidationKind::Decimal(between(Bound::Number(-0.0), Bound::Number(1.5e-8))),
            "decimal",
            "0",
            "1.5E-8",
        ),
        (
            ValidationKind::Date(between(
                date("2026-01-01"),
                date_time("2026-01-01T12:00:00"),
            )),
            "date",
            "46023",
            "46023.5",
        ),
        (
            ValidationKind::Time(between(time("00:00:00"), time("13:30:00"))),
            "time",
            "0",
            "0.5625",
        ),
        (
            ValidationKind::TextLength(between(Bound::Integer(0), Bound::Integer(10))),
            "textLength",
            "0",
            "10",
        ),
    ];
    for (kind, name, first, second) in cases {
        assert_eq!(
            element(kind),
            format!(
                r#"<dataValidation type="{name}" sqref="A1"><formula1>{first}</formula1><formula2>{second}</formula2></dataValidation>"#
            )
        );
    }
}

#[test]
fn a_date_is_the_serial_number_of_the_date_system() {
    let stated = rule(ValidationKind::Date(Comparison::Equal(date("2026-01-01"))));
    let validation = DataValidation::new(&stated, "Orders", DateSystem::Base1904).unwrap();
    assert_eq!(
        written(|out| validation.write(out, "")),
        r#"<dataValidation type="date" operator="equal" sqref="A1"><formula1>44561</formula1></dataValidation>"#
    );
}

#[test]
fn the_integers_up_to_2_to_the_53_are_written_whole() {
    let kind = ValidationKind::Whole(between(
        Bound::Integer(-9_007_199_254_740_992),
        Bound::Integer(9_007_199_254_740_992),
    ));
    assert_eq!(
        element(kind),
        r#"<dataValidation type="whole" sqref="A1"><formula1>-9007199254740992</formula1><formula2>9007199254740992</formula2></dataValidation>"#
    );
    let kind = ValidationKind::Whole(Comparison::Equal(Bound::Integer(9_007_199_254_740_991)));
    assert_eq!(
        element(kind),
        r#"<dataValidation type="whole" operator="equal" sqref="A1"><formula1>9007199254740991</formula1></dataValidation>"#
    );
}

#[test]
fn a_list_of_values_is_a_quoted_text_and_a_hidden_arrow_is_show_drop_down() {
    assert_eq!(
        element(list(&["Open", "Closed"], true)),
        r#"<dataValidation type="list" sqref="A1"><formula1>"Open,Closed"</formula1></dataValidation>"#
    );
    assert_eq!(
        element(list(&["a"], false)),
        r#"<dataValidation type="list" showDropDown="1" sqref="A1"><formula1>"a"</formula1></dataValidation>"#
    );
}

#[test]
fn a_list_formula_with_no_sheet_is_written_in_the_element() {
    assert_eq!(
        element(list_of("$A$1:$A$9", false)),
        r#"<dataValidation type="list" showDropDown="1" sqref="A1"><formula1>$A$1:$A$9</formula1></dataValidation>"#
    );
}

#[test]
fn a_list_of_a_named_sheet_is_written_in_the_extension_where_show_drop_down_shows_the_arrow() {
    let mut stated = rule(list_of("Lists!$A$1:$A$20", true));
    stated.sqref = Sqref::from(range("G2"));
    stated.allow_blank = true;
    stated.alert = Some(Alert {
        style: AlertStyle::Stop,
        title: None,
        message: None,
    });
    let validation = made(&stated);
    assert!(validation.is_extension());
    let expected = concat!(
        r#"<x14:dataValidation type="list" allowBlank="1" showDropDown="1" showErrorMessage="1">"#,
        r#"<x14:formula1><xm:f>Lists!$A$1:$A$20</xm:f></x14:formula1>"#,
        r#"<xm:sqref>G2</xm:sqref></x14:dataValidation>"#
    );
    assert_eq!(written(|out| validation.write(out, "")), expected);
    // The prefix of the sheet's elements does not change the x14 elements.
    assert_eq!(written(|out| validation.write(out, "x:")), expected);
    assert_eq!(
        element(list_of("Lists!$A$1:$A$20", false)),
        concat!(
            r#"<x14:dataValidation type="list"><x14:formula1><xm:f>Lists!$A$1:$A$20</xm:f>"#,
            r#"</x14:formula1><xm:sqref>A1</xm:sqref></x14:dataValidation>"#
        )
    );
}

#[test]
fn a_comparison_with_one_formula_that_names_a_sheet_is_written_in_the_extension() {
    let kind = ValidationKind::Decimal(Comparison::NotBetween {
        min: formula("$A1"),
        max: formula("Lists!$A$1"),
    });
    assert_eq!(
        element(kind),
        concat!(
            r#"<x14:dataValidation type="decimal" operator="notBetween">"#,
            r#"<x14:formula1><xm:f>Orders!$A1</xm:f></x14:formula1>"#,
            r#"<x14:formula2><xm:f>Lists!$A$1</xm:f></x14:formula2>"#,
            r#"<xm:sqref>A1</xm:sqref></x14:dataValidation>"#
        )
    );
    let kind = ValidationKind::Whole(between(Bound::Integer(1), formula("Lists!$A$1")));
    assert_eq!(
        element(kind),
        concat!(
            r#"<x14:dataValidation type="whole">"#,
            r#"<x14:formula1><xm:f>1</xm:f></x14:formula1>"#,
            r#"<x14:formula2><xm:f>Lists!$A$1</xm:f></x14:formula2>"#,
            r#"<xm:sqref>A1</xm:sqref></x14:dataValidation>"#
        )
    );
}

#[test]
fn the_prefix_goes_before_each_element_of_the_sheet() {
    let validation = made(&rule(ValidationKind::Whole(between(
        Bound::Integer(1),
        Bound::Integer(2),
    ))));
    assert_eq!(
        written(|out| validation.write(out, "x:")),
        r#"<x:dataValidation type="whole" sqref="A1"><x:formula1>1</x:formula1><x:formula2>2</x:formula2></x:dataValidation>"#
    );
}

#[test]
fn formulas_and_list_values_are_escaped_as_text() {
    assert_eq!(
        element(list(&["say \"hi\"", "a&b", "<c>", "x\ny", "_x0041_"], true)),
        "<dataValidation type=\"list\" sqref=\"A1\"><formula1>\"say \"\"hi\"\",a&amp;b,&lt;c&gt;,x\ny,_x005F_x0041_\"</formula1></dataValidation>"
    );
    assert_eq!(
        element(ValidationKind::Custom("A1<>\"_x0041_&\"".to_owned())),
        r#"<dataValidation type="custom" sqref="A1"><formula1>A1&lt;&gt;"_x005F_x0041_&amp;"</formula1></dataValidation>"#
    );
}

#[test]
fn titles_and_messages_are_escaped_as_attribute_values() {
    let mut stated = rule(ValidationKind::Custom("TRUE".to_owned()));
    stated.prompt = Some(Prompt {
        title: Some("a\"b".to_owned()),
        message: "<&>\r\n\t_x0041_".to_owned(),
    });
    let validation = made(&stated);
    assert_eq!(
        written(|out| validation.write(out, "")),
        concat!(
            r#"<dataValidation type="custom" showInputMessage="1" promptTitle="a&quot;b" "#,
            r#"prompt="&lt;&amp;&gt;_x000D__x000A__x0009__x005F_x0041_" sqref="A1">"#,
            r#"<formula1>TRUE</formula1></dataValidation>"#
        )
    );
}

#[test]
fn a_formula_of_the_extension_is_escaped_as_text() {
    assert_eq!(
        element(ValidationKind::Custom(
            "Lists!$A$1<>\"<&_x0041_>\"".to_owned()
        )),
        concat!(
            r#"<x14:dataValidation type="custom"><x14:formula1>"#,
            r#"<xm:f>Lists!$A$1&lt;&gt;"&lt;&amp;_x005F_x0041_&gt;"</xm:f>"#,
            r#"</x14:formula1><xm:sqref>A1</xm:sqref></x14:dataValidation>"#
        )
    );
}

#[test]
fn every_attribute_of_the_extension_is_written() {
    let mut stated = rule(ValidationKind::Whole(Comparison::GreaterThan(formula(
        "Lists!$A$1",
    ))));
    stated.allow_blank = true;
    stated.prompt = Some(Prompt {
        title: Some("P".to_owned()),
        message: "M".to_owned(),
    });
    stated.alert = Some(Alert {
        style: AlertStyle::Warning,
        title: Some("T".to_owned()),
        message: Some("E".to_owned()),
    });
    let validation = made(&stated);
    assert_eq!(
        written(|out| validation.write(out, "")),
        concat!(
            r#"<x14:dataValidation type="whole" errorStyle="warning" operator="greaterThan" "#,
            r#"allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="T" "#,
            r#"error="E" promptTitle="P" prompt="M">"#,
            r#"<x14:formula1><xm:f>Lists!$A$1</xm:f></x14:formula1>"#,
            r#"<xm:sqref>A1</xm:sqref></x14:dataValidation>"#
        )
    );
}

#[test]
fn the_rule_sheet_put_in_front_of_a_reference_is_quoted_and_escaped() {
    let stated = rule(ValidationKind::Whole(between(
        formula("$A1"),
        formula("Lists!$A$1"),
    )));
    let validation = DataValidation::new(&stated, "A&B's", DateSystem::Compatibility1900).unwrap();
    assert_eq!(
        written(|out| validation.write(out, "")),
        concat!(
            r#"<x14:dataValidation type="whole">"#,
            r#"<x14:formula1><xm:f>'A&amp;B''s'!$A1</xm:f></x14:formula1>"#,
            r#"<x14:formula2><xm:f>Lists!$A$1</xm:f></x14:formula2>"#,
            r#"<xm:sqref>A1</xm:sqref></x14:dataValidation>"#
        )
    );
}

#[test]
fn a_failure_of_the_output_at_any_byte_is_returned() {
    let mut stated = rule(ValidationKind::Whole(between(
        Bound::Integer(1),
        Bound::Integer(2),
    )));
    stated.prompt = Some(Prompt {
        title: None,
        message: "M".to_owned(),
    });
    let plain = made(&stated);
    let extension = made(&rule(list_of("Lists!$A$1", true)));
    for validation in [plain, extension] {
        let whole = written(|out| validation.write(out, "")).len();
        for fail_after in 0..whole {
            let mut sink = crate::tests::Sink::failing_after(fail_after);
            assert!(validation.write(&mut sink, "").is_err(), "{fail_after}");
        }
    }
}
