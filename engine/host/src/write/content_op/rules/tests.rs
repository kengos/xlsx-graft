//! The values the four rule ops are read as: each type of data validation,
//! each rule of conditional format, the points and the defaults of the keys
//! left out. The faults are in `write/tests/rules/`.

use super::bound::Bound;
use super::conditional::{FormatOp, FormatRule, Period, TextRule};
use super::messages::{Alert, AlertStyle, Prompt};
use super::points::{IconSetType, Point, PointKind};
use super::validation::{ListSource, ValidationKind, ValidationOp};
use super::{Comparison, Operands, Operator};
use crate::write::content_op::{ContentFault, ContentOp, read};
use crate::write::fields::Object;
use crate::write::op;
use xlsx_graft_cell::{Date, DateTime, Time};
use xlsx_graft_style::Color;
use xlsx_graft_write::sheet::CellRange;

/// The op `text` read, with the sheet it names.
fn content(text: &str) -> (String, ContentOp) {
    let mut raw = op::read(1, text.as_bytes().to_vec()).unwrap();
    match read(&mut raw, &mut || Ok([0; 16])) {
        Ok(found) => {
            let found = found.unwrap();
            (found.sheet, found.op)
        }
        Err(ContentFault::Op(fault)) => panic!("{text}: {fault:?}"),
        Err(ContentFault::Salt(error)) => panic!("{error}"),
    }
}

fn validation(keys: &str) -> ValidationOp {
    let text = format!(r#"{{"op":"dataValidation","sheet":"S","range":"A1:B2"{keys}}}"#);
    match content(&text) {
        (sheet, ContentOp::DataValidation(rule)) => {
            assert_eq!(sheet, "S");
            rule
        }
        _ => panic!("not a data validation: {text}"),
    }
}

fn format(keys: &str) -> FormatOp {
    let text = format!(r#"{{"op":"conditionalFormat","sheet":"S","range":"A1:B2"{keys}}}"#);
    match content(&text) {
        (sheet, ContentOp::ConditionalFormat(rule)) => {
            assert_eq!(sheet, "S");
            rule
        }
        _ => panic!("not a conditional format: {text}"),
    }
}

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn one(operator: Operator, bound: Bound) -> Comparison {
    Comparison {
        operator,
        operands: Operands::One(bound),
    }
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

fn red() -> Color {
    Color::Rgb([0xFF, 0xF8, 0x69, 0x6B])
}

fn stop() -> Alert {
    Alert::Shown {
        style: AlertStyle::Stop,
        title: None,
        message: None,
    }
}

#[test]
fn a_comparison_data_validation_is_its_type_operator_and_bounds() {
    let rule = validation(
        r#","type":"whole","operator":"between","min":1,"max":{"formula":"Settings!$B$1"}"#,
    );
    let expected = ValidationOp {
        range: range("A1:B2"),
        kind: ValidationKind::Whole(Comparison {
            operator: Operator::Between,
            operands: Operands::Two {
                min: Bound::Integer(1),
                max: formula("Settings!$B$1"),
            },
        }),
        allow_blank: true,
        prompt: None,
        alert: stop(),
    };
    assert_eq!(rule, expected);
    // The corners of a range are read in either order.
    let flipped =
        r#"{"op":"dataValidation","sheet":"S","range":"B2:A1","type":"custom","formula":"1"}"#;
    let ContentOp::DataValidation(rule) = content(flipped).1 else {
        panic!("not a data validation");
    };
    assert_eq!(rule.range, range("A1:B2"));
}

#[test]
fn each_type_is_read_with_the_bound_forms_it_takes() {
    let kinds = |keys: &str| validation(keys).kind;
    assert_eq!(
        kinds(r#","type":"decimal","operator":"notBetween","min":-1.5,"max":{"number":2}"#),
        ValidationKind::Decimal(Comparison {
            operator: Operator::NotBetween,
            operands: Operands::Two {
                min: Bound::Number(-1.5),
                max: Bound::Integer(2),
            },
        })
    );
    assert_eq!(
        kinds(r#","type":"textLength","operator":"lessThanOrEqual","value":0"#),
        ValidationKind::TextLength(one(Operator::LessThanOrEqual, Bound::Integer(0)))
    );
    assert_eq!(
        kinds(r#","type":"date","operator":"greaterThan","value":{"date":"2026-01-01"}"#),
        ValidationKind::Date(one(Operator::GreaterThan, date("2026-01-01")))
    );
    assert_eq!(
        kinds(r#","type":"date","operator":"lessThan","value":{"datetime":"2026-01-01T01:00"}"#),
        ValidationKind::Date(one(
            Operator::LessThan,
            Bound::DateTime(DateTime::from_iso("2026-01-01T01:00").unwrap())
        ))
    );
    assert_eq!(
        kinds(r#","type":"time","operator":"notEqual","value":{"time":"01:00"}"#),
        ValidationKind::Time(one(Operator::NotEqual, time("01:00")))
    );
    assert_eq!(
        kinds(r#","type":"whole","operator":"greaterThanOrEqual","value":{"formula":"A1"}"#),
        ValidationKind::Whole(one(Operator::GreaterThanOrEqual, formula("A1")))
    );
    assert_eq!(
        kinds(r#","type":"whole","operator":"equal","value":-3"#),
        ValidationKind::Whole(one(Operator::Equal, Bound::Integer(-3)))
    );
}

#[test]
fn a_list_is_its_values_or_its_formula_and_its_dropdown_is_shown_unless_it_is_false() {
    let values = |keys: &str| validation(keys).kind;
    let listed = ListSource::Values(vec!["Open".to_owned(), "Shipped".to_owned()]);
    assert_eq!(
        values(r#","type":"list","values":["Open","Shipped"]"#),
        ValidationKind::List {
            source: listed.clone(),
            dropdown: true
        }
    );
    assert_eq!(
        values(r#","type":"list","values":["Open","Shipped"],"dropdown":false"#),
        ValidationKind::List {
            source: listed,
            dropdown: false
        }
    );
    assert_eq!(
        values(r#","type":"list","formula":"Lists!$A$1:$A$20","dropdown":true"#),
        ValidationKind::List {
            source: ListSource::Formula("Lists!$A$1:$A$20".to_owned()),
            dropdown: true
        }
    );
    assert_eq!(
        values(r#","type":"custom","formula":"A1>0""#),
        ValidationKind::Custom("A1>0".to_owned())
    );
}

#[test]
fn the_prompt_the_alert_and_allow_blank_have_the_defaults_of_excel() {
    let plain = validation(r#","type":"custom","formula":"1""#);
    assert!(plain.allow_blank);
    assert_eq!(plain.prompt, None);
    assert_eq!(plain.alert, stop());
    let rule = validation(
        r#","type":"custom","formula":"1","allowBlank":false,"prompt":{"title":"Date","message":"Order date"},"alert":{"style":"warning","title":"Oops","message":"Not a date"}"#,
    );
    assert!(!rule.allow_blank);
    assert_eq!(
        rule.prompt,
        Some(Prompt {
            title: Some("Date".to_owned()),
            message: "Order date".to_owned()
        })
    );
    assert_eq!(
        rule.alert,
        Alert::Shown {
            style: AlertStyle::Warning,
            title: Some("Oops".to_owned()),
            message: Some("Not a date".to_owned())
        }
    );
    let message_only = validation(r#","type":"custom","formula":"1","prompt":{"message":"m"}"#);
    assert_eq!(
        message_only.prompt,
        Some(Prompt {
            title: None,
            message: "m".to_owned()
        })
    );
    let hidden = validation(r#","type":"custom","formula":"1","alert":{"show":false}"#);
    assert_eq!(hidden.alert, Alert::Hidden);
    for (name, style) in [
        ("stop", AlertStyle::Stop),
        ("warning", AlertStyle::Warning),
        ("information", AlertStyle::Information),
    ] {
        let keys = format!(r#","type":"custom","formula":"1","alert":{{"style":"{name}"}}"#);
        let expected = Alert::Shown {
            style,
            title: None,
            message: None,
        };
        assert_eq!(validation(&keys).alert, expected, "{name}");
    }
}

#[test]
fn every_operator_is_read_as_its_own() {
    let table = [
        ("equal", Operator::Equal),
        ("notEqual", Operator::NotEqual),
        ("lessThan", Operator::LessThan),
        ("lessThanOrEqual", Operator::LessThanOrEqual),
        ("greaterThan", Operator::GreaterThan),
        ("greaterThanOrEqual", Operator::GreaterThanOrEqual),
    ];
    for (name, operator) in table {
        let keys = format!(r#","type":"whole","operator":"{name}","value":1"#);
        let expected = ValidationKind::Whole(one(operator, Bound::Integer(1)));
        assert_eq!(validation(&keys).kind, expected, "{name}");
    }
    for (name, operator) in [
        ("between", Operator::Between),
        ("notBetween", Operator::NotBetween),
    ] {
        let keys = format!(r#","type":"whole","operator":"{name}","min":1,"max":2"#);
        let expected = ValidationKind::Whole(Comparison {
            operator,
            operands: Operands::Two {
                min: Bound::Integer(1),
                max: Bound::Integer(2),
            },
        });
        assert_eq!(validation(&keys).kind, expected, "{name}");
    }
}

fn styled(rule: FormatRule) -> FormatOp {
    FormatOp {
        range: range("A1:B2"),
        rule,
        style: Some("Red".to_owned()),
        stop_if_true: false,
    }
}

#[test]
fn a_rule_that_formats_cells_is_read_with_its_style_and_stop_if_true() {
    assert_eq!(
        format(r#","rule":"cellIs","operator":"greaterThan","value":1000,"style":"Red""#),
        styled(FormatRule::CellIs(one(
            Operator::GreaterThan,
            Bound::Integer(1000)
        )))
    );
    assert_eq!(
        format(r#","rule":"cellIs","operator":"equal","value":{"string":"Closed"},"style":"Red""#),
        styled(FormatRule::CellIs(one(
            Operator::Equal,
            Bound::Text("Closed".to_owned())
        )))
    );
    assert_eq!(
        format(
            r#","rule":"cellIs","operator":"between","min":{"date":"2026-01-01"},"max":{"time":"01:00"},"style":"Red""#
        ),
        styled(FormatRule::CellIs(Comparison {
            operator: Operator::Between,
            operands: Operands::Two {
                min: date("2026-01-01"),
                max: time("01:00"),
            },
        }))
    );
    assert_eq!(
        format(
            r#","rule":"expression","formula":"$H2=\"Closed\"","style":"Red","stopIfTrue":true"#
        ),
        FormatOp {
            stop_if_true: true,
            ..styled(FormatRule::Expression("$H2=\"Closed\"".to_owned()))
        }
    );
}

#[test]
fn the_simple_rules_are_read_as_their_own() {
    let rules = [
        ("uniqueValues", FormatRule::UniqueValues),
        ("duplicateValues", FormatRule::DuplicateValues),
        ("containsBlanks", FormatRule::Blanks(true)),
        ("notContainsBlanks", FormatRule::Blanks(false)),
        ("containsErrors", FormatRule::Errors(true)),
        ("notContainsErrors", FormatRule::Errors(false)),
    ];
    for (name, rule) in rules {
        let keys = format!(r#","rule":"{name}","style":"Red""#);
        assert_eq!(format(&keys), styled(rule), "{name}");
    }
    let texts = [
        ("containsText", TextRule::Contains),
        ("notContainsText", TextRule::NotContains),
        ("beginsWith", TextRule::BeginsWith),
        ("endsWith", TextRule::EndsWith),
    ];
    for (name, kind) in texts {
        let keys = format!(r#","rule":"{name}","text":"urgent","style":"Red""#);
        let rule = FormatRule::Text {
            kind,
            text: "urgent".to_owned(),
        };
        assert_eq!(format(&keys), styled(rule), "{name}");
    }
}

#[test]
fn top_bottom_average_and_period_rules_are_read_with_their_numbers() {
    let keys = |rule: &str, more: &str| format!(r#","rule":"{rule}"{more},"style":"Red""#);
    assert_eq!(
        format(&keys("top", r#","rank":10,"percent":true"#)),
        styled(FormatRule::Top {
            rank: 10,
            percent: true
        })
    );
    assert_eq!(
        format(&keys("bottom", r#","rank":1000"#)),
        styled(FormatRule::Bottom {
            rank: 1000,
            percent: false
        })
    );
    assert_eq!(
        format(&keys("aboveAverage", "")),
        styled(FormatRule::Average {
            above: true,
            or_equal: false,
            std_dev: None
        })
    );
    assert_eq!(
        format(&keys("belowAverage", r#","orEqual":true"#)),
        styled(FormatRule::Average {
            above: false,
            or_equal: true,
            std_dev: None
        })
    );
    assert_eq!(
        format(&keys("aboveAverage", r#","stdDev":3"#)),
        styled(FormatRule::Average {
            above: true,
            or_equal: false,
            std_dev: Some(3)
        })
    );
    let periods = [
        ("today", Period::Today),
        ("yesterday", Period::Yesterday),
        ("tomorrow", Period::Tomorrow),
        ("last7Days", Period::Last7Days),
        ("thisWeek", Period::ThisWeek),
        ("lastWeek", Period::LastWeek),
        ("nextWeek", Period::NextWeek),
        ("thisMonth", Period::ThisMonth),
        ("lastMonth", Period::LastMonth),
        ("nextMonth", Period::NextMonth),
    ];
    for (name, period) in periods {
        let more = format!(r#","period":"{name}""#);
        let expected = styled(FormatRule::TimePeriod(period));
        assert_eq!(format(&keys("timePeriod", &more)), expected, "{name}");
    }
}

fn point(kind: PointKind, value: Option<Bound>, color: Option<Color>) -> Point {
    Point { kind, value, color }
}

#[test]
fn a_color_scale_is_its_points_with_their_values_and_colors() {
    let rule = format(
        r##","rule":"colorScale","points":[{"type":"min","color":"#F8696B"},{"type":"percentile","value":50,"color":{"theme":4,"tint":0.5}},{"type":"formula","value":{"formula":"AVERAGE(A1:A9)"},"color":"#63BE7B"}]"##,
    );
    assert_eq!(
        rule,
        FormatOp {
            range: range("A1:B2"),
            rule: FormatRule::ColorScale(vec![
                point(PointKind::Min, None, Some(red())),
                point(
                    PointKind::Percentile,
                    Some(Bound::Integer(50)),
                    Some(Color::Theme {
                        index: 4,
                        tint: Some(0.5)
                    })
                ),
                point(
                    PointKind::Formula,
                    Some(formula("AVERAGE(A1:A9)")),
                    Some(Color::Rgb([0xFF, 0x63, 0xBE, 0x7B]))
                ),
            ]),
            style: None,
            stop_if_true: false,
        }
    );
    let kinds = format(
        r##","rule":"colorScale","points":[{"type":"max","color":"#000000"},{"type":"number","value":{"number":-2},"color":"#000000"},{"type":"percent","value":10,"color":"#000000"}]"##,
    );
    let FormatRule::ColorScale(points) = kinds.rule else {
        panic!("not a color scale");
    };
    let found: Vec<(PointKind, Option<Bound>)> = points
        .into_iter()
        .map(|point| (point.kind, point.value))
        .collect();
    assert_eq!(
        found,
        [
            (PointKind::Max, None),
            (PointKind::Number, Some(Bound::Integer(-2))),
            (PointKind::Percent, Some(Bound::Integer(10))),
        ]
    );
}

#[test]
fn a_data_bar_has_a_color_two_points_or_none_and_shows_its_value_unless_it_is_false() {
    let bar = format(r##","rule":"dataBar","color":"#F8696B""##);
    assert_eq!(
        bar.rule,
        FormatRule::DataBar {
            points: None,
            color: red(),
            show_value: true
        }
    );
    assert_eq!((bar.style, bar.stop_if_true), (None, false));
    let bar = format(
        r##","rule":"dataBar","color":"#F8696B","showValue":false,"points":[{"type":"number","value":0},{"type":"percent","value":90}]"##,
    );
    assert_eq!(
        bar.rule,
        FormatRule::DataBar {
            points: Some([
                point(PointKind::Number, Some(Bound::Integer(0)), None),
                point(PointKind::Percent, Some(Bound::Integer(90)), None),
            ]),
            color: red(),
            show_value: false
        }
    );
}

#[test]
fn an_icon_set_is_its_name_and_points_and_is_not_reversed_unless_it_is_true() {
    let points = r#"[{"type":"percent","value":0},{"type":"number","value":10},{"type":"formula","value":{"formula":"B1"}}]"#;
    let set = format(&format!(
        r#","rule":"iconSet","iconSet":"3TrafficLights1","points":{points}"#
    ));
    let expected_points = vec![
        point(PointKind::Percent, Some(Bound::Integer(0)), None),
        point(PointKind::Number, Some(Bound::Integer(10)), None),
        point(PointKind::Formula, Some(formula("B1")), None),
    ];
    assert_eq!(
        set.rule,
        FormatRule::IconSet {
            set: IconSetType::TrafficLights3,
            points: expected_points.clone(),
            reverse: false,
            show_value: true
        }
    );
    let reversed = format(&format!(
        r#","rule":"iconSet","iconSet":"3Arrows","reverse":true,"showValue":false,"points":{points}"#
    ));
    assert_eq!(
        reversed.rule,
        FormatRule::IconSet {
            set: IconSetType::Arrows3,
            points: expected_points,
            reverse: true,
            show_value: false
        }
    );
}

#[test]
fn each_icon_set_is_read_as_its_own_with_the_number_of_icons_it_has() {
    let table = [
        ("3Arrows", IconSetType::Arrows3, 3),
        ("3ArrowsGray", IconSetType::Arrows3Gray, 3),
        ("3Flags", IconSetType::Flags3, 3),
        ("3TrafficLights1", IconSetType::TrafficLights3, 3),
        ("3TrafficLights2", IconSetType::TrafficLights3Rimmed, 3),
        ("3Signs", IconSetType::Signs3, 3),
        ("3Symbols", IconSetType::Symbols3, 3),
        ("3Symbols2", IconSetType::Symbols3Plain, 3),
        ("4Arrows", IconSetType::Arrows4, 4),
        ("4ArrowsGray", IconSetType::Arrows4Gray, 4),
        ("4RedToBlack", IconSetType::RedToBlack4, 4),
        ("4Rating", IconSetType::Rating4, 4),
        ("4TrafficLights", IconSetType::TrafficLights4, 4),
        ("5Arrows", IconSetType::Arrows5, 5),
        ("5ArrowsGray", IconSetType::Arrows5Gray, 5),
        ("5Rating", IconSetType::Rating5, 5),
        ("5Quarters", IconSetType::Quarters5, 5),
    ];
    for (name, set, icons) in table {
        let point = r#"{"type":"percent","value":1}"#;
        let points = vec![point; icons].join(",");
        let keys = format!(r#","rule":"iconSet","iconSet":"{name}","points":[{points}]"#);
        let FormatRule::IconSet {
            set: found, points, ..
        } = format(&keys).rule
        else {
            panic!("not an icon set: {name}");
        };
        assert_eq!((found, points.len()), (set, icons), "{name}");
    }
}

#[test]
fn a_remove_op_is_its_sheet_and_its_range() {
    for name in ["removeDataValidation", "removeConditionalFormat"] {
        let text = format!(r#"{{"op":"{name}","sheet":"Data","range":"C3:A1"}}"#);
        let (sheet, op) = content(&text);
        assert_eq!(sheet, "Data");
        match op {
            ContentOp::RemoveDataValidation(found) => {
                assert_eq!((name, found), ("removeDataValidation", range("A1:C3")));
            }
            ContentOp::RemoveConditionalFormat(found) => {
                assert_eq!((name, found), ("removeConditionalFormat", range("A1:C3")));
            }
            _ => panic!("not a remove op: {name}"),
        }
    }
}

#[test]
fn a_bound_that_is_not_there_is_none() {
    let value = serde_json::json!({"op": "dataValidation"});
    let root = Object::root(&value).unwrap();
    assert_eq!(
        super::bound::read(&root, "min", &super::bound::WHOLE),
        Ok(None)
    );
}
