//! What `DataValidation::new` refuses, the values at each limit that it
//! takes, and which of two faults it reports.

use super::validation_elements::rule;
use crate::formula::{FormulaError, RuleFormulaError};
use crate::sheet::{
    Alert, AlertStyle, Bound, CellValueReason, Comparison, DataValidation, DataValidationError,
    ListSource, Prompt, ValidationKind, ValidationRule, ValidationText,
};
use xlsx_graft_cell::{Date, DateSystem, DateTime, Time};

/// The error `rule` is refused with, or `None` when it is taken.
fn refusal(rule: &ValidationRule, system: DateSystem) -> Option<DataValidationError> {
    DataValidation::new(rule, "Orders", system).err()
}

fn of(kind: ValidationKind) -> Option<DataValidationError> {
    refusal(&rule(kind), DateSystem::Compatibility1900)
}

fn equal(bound: Bound) -> Comparison {
    Comparison::Equal(bound)
}

fn between(min: Bound, max: Bound) -> Comparison {
    Comparison::Between { min, max }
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

fn values(values: &[&str]) -> ValidationKind {
    ValidationKind::List {
        source: ListSource::Values(values.iter().map(|&v| v.to_owned()).collect()),
        dropdown: true,
    }
}

fn negative(index: usize) -> Option<DataValidationError> {
    Some(DataValidationError::NegativeLength { index })
}

fn kind_of(index: usize) -> Option<DataValidationError> {
    Some(DataValidationError::BoundKind { index })
}

fn value_of(index: usize, reason: CellValueReason) -> Option<DataValidationError> {
    Some(DataValidationError::BoundValue { index, reason })
}

#[test]
fn each_kind_takes_only_bounds_of_its_types_and_formulas() {
    type Kind = fn(Comparison) -> ValidationKind;
    let bounds = || {
        [
            Bound::Integer(1),
            Bound::Number(1.0),
            date("2026-01-01"),
            time("12:00:00"),
            date_time("2026-01-01T12:00:00"),
            Bound::Formula("A1".to_owned()),
        ]
    };
    let cases: [(Kind, [bool; 6]); 5] = [
        (
            ValidationKind::Whole,
            [true, false, false, false, false, true],
        ),
        (
            ValidationKind::Decimal,
            [true, true, false, false, false, true],
        ),
        (
            ValidationKind::Date,
            [false, false, true, false, true, true],
        ),
        (
            ValidationKind::Time,
            [false, false, false, true, false, true],
        ),
        (
            ValidationKind::TextLength,
            [true, false, false, false, false, true],
        ),
    ];
    for (kind, takes) in cases {
        for (bound, taken) in bounds().into_iter().zip(takes) {
            let expected = if taken { None } else { kind_of(0) };
            assert_eq!(of(kind(equal(bound.clone()))), expected, "{bound:?}");
        }
    }
}

#[test]
fn a_length_of_text_is_0_or_more() {
    let length = |n| of(ValidationKind::TextLength(equal(Bound::Integer(n))));
    assert_eq!(length(0), None);
    assert_eq!(length(-1), negative(0));
    assert_eq!(length(i64::MIN), negative(0));
    // The sign of a bound is checked with its type, bound by bound and
    // before the formulas.
    let kind = |min, max| of(ValidationKind::TextLength(between(min, max)));
    let formula = Bound::Formula("{1}".to_owned());
    assert_eq!(kind(formula, Bound::Integer(-1)), negative(1));
    assert_eq!(kind(Bound::Number(1.0), Bound::Integer(-1)), kind_of(0));
}

#[test]
fn an_integer_past_2_to_the_53_is_refused() {
    for past in [9_007_199_254_740_993, -9_007_199_254_740_993, i64::MIN] {
        assert_eq!(
            of(ValidationKind::Whole(equal(Bound::Integer(past)))),
            value_of(0, CellValueReason::InexactInteger),
            "{past}"
        );
    }
}

#[test]
fn a_number_that_is_not_finite_is_refused() {
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            of(ValidationKind::Decimal(equal(Bound::Number(number)))),
            value_of(0, CellValueReason::NotFinite),
            "{number}"
        );
    }
}

#[test]
fn a_date_before_the_first_day_of_the_date_system_is_refused() {
    for (system, last_refused, first_taken) in [
        (DateSystem::Compatibility1900, "1899-12-31", "1900-01-01"),
        (DateSystem::Base1904, "1903-12-31", "1904-01-01"),
    ] {
        let noon = date_time(&format!("{last_refused}T12:00:00"));
        for bound in [date(last_refused), noon] {
            let stated = rule(ValidationKind::Date(equal(bound)));
            assert_eq!(
                refusal(&stated, system),
                value_of(0, CellValueReason::DateOutOfRange),
                "{system:?}"
            );
        }
        let stated = rule(ValidationKind::Date(equal(date(first_taken))));
        assert_eq!(refusal(&stated, system), None, "{system:?}");
    }
}

#[test]
fn a_minimum_above_the_maximum_is_refused_when_neither_is_a_formula() {
    let cases = [
        ValidationKind::Whole(between(Bound::Integer(2), Bound::Integer(1))),
        ValidationKind::Decimal(between(Bound::Number(1.5), Bound::Integer(1))),
        ValidationKind::Date(between(
            date_time("2026-01-01T00:00:01"),
            date("2026-01-01"),
        )),
        ValidationKind::Time(between(time("00:00:01"), time("00:00:00"))),
        ValidationKind::TextLength(Comparison::NotBetween {
            min: Bound::Integer(2),
            max: Bound::Integer(1),
        }),
    ];
    for kind in cases {
        assert_eq!(of(kind), Some(DataValidationError::MinAfterMax));
    }
    let formula = || Bound::Formula("A1".to_owned());
    for comparison in [
        between(Bound::Integer(1), Bound::Integer(1)),
        between(formula(), Bound::Integer(1)),
        between(Bound::Integer(2), formula()),
    ] {
        assert_eq!(of(ValidationKind::Whole(comparison)), None);
    }
    let same = between(date_time("2026-01-01T00:00:00"), date("2026-01-01"));
    assert_eq!(of(ValidationKind::Date(same)), None);
}

#[test]
fn a_list_of_values_takes_no_empty_value_and_no_comma() {
    assert_eq!(of(values(&[])), Some(DataValidationError::ListEmpty));
    assert_eq!(
        of(values(&["a", ""])),
        Some(DataValidationError::ListValueEmpty { index: 1 })
    );
    assert_eq!(
        of(values(&["a", "b,c"])),
        Some(DataValidationError::ListValueComma { index: 1 })
    );
}

#[test]
fn a_list_of_values_is_255_code_units_at_most_with_its_commas() {
    let (a, b) = ("a".repeat(127), "b".repeat(127));
    assert_eq!(of(values(&[&a, &b])), None);
    let over = "b".repeat(128);
    let error = |units| Some(DataValidationError::ListTooLong { units, limit: 255 });
    assert_eq!(of(values(&[&a, &over])), error(256));
    // A character past U+FFFF is two code units.
    let pairs = "\u{1F600}".repeat(126);
    assert_eq!(of(values(&[&pairs, "ab"])), None);
    assert_eq!(of(values(&[&pairs, "abc"])), error(256));
}

/// A rule with the four titles and messages of the lengths given, in the
/// order they are checked.
fn with_texts(lengths: [usize; 4]) -> ValidationRule {
    let [prompt_title, prompt, alert_title, alert] = lengths.map(|length| "a".repeat(length));
    let mut stated = rule(ValidationKind::Custom("TRUE".to_owned()));
    stated.prompt = Some(Prompt {
        title: Some(prompt_title),
        message: prompt,
    });
    stated.alert = Some(Alert {
        style: AlertStyle::Stop,
        title: Some(alert_title),
        message: Some(alert),
    });
    stated
}

fn too_long(text: ValidationText, units: usize, limit: usize) -> Option<DataValidationError> {
    Some(DataValidationError::TextTooLong { text, units, limit })
}

#[test]
fn titles_and_messages_have_their_longest_lengths() {
    let system = DateSystem::Compatibility1900;
    assert_eq!(refusal(&with_texts([32, 255, 32, 224]), system), None);
    let title = too_long(ValidationText::PromptTitle, 33, 32);
    let prompt = too_long(ValidationText::Prompt, 256, 255);
    let alert_title = too_long(ValidationText::AlertTitle, 33, 32);
    let alert = too_long(ValidationText::Alert, 225, 224);
    for (lengths, error) in [
        ([33, 255, 32, 224], &title),
        ([32, 256, 32, 224], &prompt),
        ([32, 255, 33, 224], &alert_title),
        ([32, 255, 32, 225], &alert),
        // The first of the four that is too long is reported.
        ([33, 256, 33, 225], &title),
        ([32, 256, 33, 225], &prompt),
        ([32, 255, 33, 225], &alert_title),
    ] {
        assert_eq!(&refusal(&with_texts(lengths), system), error, "{lengths:?}");
    }
}

#[test]
fn a_title_is_counted_in_utf_16_code_units() {
    let system = DateSystem::Compatibility1900;
    let titled = |title: String| {
        let mut stated = with_texts([0, 0, 0, 0]);
        stated.prompt = Some(Prompt {
            title: Some(title),
            message: String::new(),
        });
        refusal(&stated, system)
    };
    assert_eq!(titled("\u{1F600}".repeat(16)), None);
    assert_eq!(
        titled(format!("{}a", "\u{1F600}".repeat(16))),
        too_long(ValidationText::PromptTitle, 33, 32)
    );
}

#[test]
fn a_formula_that_is_refused_is_reported_with_its_position() {
    let formula = |text: &str| Bound::Formula(text.to_owned());
    let at = |index, error| Some(DataValidationError::Formula { index, error });
    assert_eq!(
        of(ValidationKind::Whole(between(
            Bound::Integer(1),
            formula("{1}")
        ))),
        at(1, RuleFormulaError::ArrayConstant)
    );
    assert_eq!(
        of(ValidationKind::Custom("=A1".to_owned())),
        at(0, RuleFormulaError::Formula(FormulaError::LeadingEquals))
    );
    let list = ValidationKind::List {
        source: ListSource::Formula("Lists!A1+1".to_owned()),
        dropdown: true,
    };
    assert_eq!(of(list), at(0, RuleFormulaError::ListNotReference));
    // A list formula is judged as a list, another formula is not.
    assert_eq!(of(ValidationKind::Custom("Lists!A1+1".to_owned())), None);
}

#[test]
fn an_empty_formula_is_refused_with_its_position() {
    let formula = |text: &str| Bound::Formula(text.to_owned());
    let empty = Some(DataValidationError::Formula {
        index: 0,
        error: RuleFormulaError::Empty,
    });
    assert_eq!(of(ValidationKind::Custom(String::new())), empty);
    let kind = ValidationKind::Whole(between(formula(""), formula("Lists!$A$1")));
    assert_eq!(of(kind), empty);
}

#[test]
fn of_two_faults_the_one_checked_first_is_reported() {
    let past = Bound::Integer(9_007_199_254_740_993);
    // The type of a bound, then its value, bound by bound.
    assert_eq!(
        of(ValidationKind::Whole(between(Bound::Number(1.5), past))),
        kind_of(0)
    );
    assert_eq!(
        of(ValidationKind::Decimal(between(
            Bound::Number(f64::NAN),
            date("2026-01-01")
        ))),
        value_of(0, CellValueReason::NotFinite)
    );
    // The bounds before the formulas: the fault of the second bound is
    // reported before that of the formula of the first.
    let formula = Bound::Formula("{1}".to_owned());
    assert_eq!(
        of(ValidationKind::Whole(between(formula, Bound::Number(1.5)))),
        kind_of(1)
    );
    // The bounds before their order.
    assert_eq!(
        of(ValidationKind::Whole(between(
            Bound::Integer(5),
            Bound::Integer(-9_007_199_254_740_993)
        ))),
        value_of(1, CellValueReason::InexactInteger)
    );
    // The values of a list one by one before the whole length.
    assert_eq!(
        of(values(&["a,b", ""])),
        Some(DataValidationError::ListValueComma { index: 0 })
    );
    assert_eq!(
        of(values(&[&"a".repeat(300), ""])),
        Some(DataValidationError::ListValueEmpty { index: 1 })
    );
    // Bounds, lists and formulas before titles and messages.
    for (kind, error) in [
        (
            ValidationKind::Whole(between(Bound::Integer(5), Bound::Integer(1))),
            DataValidationError::MinAfterMax,
        ),
        (values(&[]), DataValidationError::ListEmpty),
        (
            ValidationKind::Custom("{1}".to_owned()),
            DataValidationError::Formula {
                index: 0,
                error: RuleFormulaError::ArrayConstant,
            },
        ),
    ] {
        let mut stated = with_texts([33, 0, 0, 0]);
        stated.kind = kind;
        assert_eq!(refusal(&stated, DateSystem::Compatibility1900), Some(error));
    }
}

#[test]
fn each_refusal_says_why() {
    let text = |text, units, limit| DataValidationError::TextTooLong { text, units, limit };
    for (error, said) in [
        (
            DataValidationError::BoundKind { index: 1 },
            "the bound at index 1 is of a type the rule does not take",
        ),
        (
            DataValidationError::NegativeLength { index: 0 },
            "the bound at index 0 is a negative length of a text",
        ),
        (
            DataValidationError::BoundValue {
                index: 0,
                reason: CellValueReason::NotFinite,
            },
            "the bound at index 0 cannot be written: the number is not finite",
        ),
        (
            DataValidationError::MinAfterMax,
            "the minimum is greater than the maximum",
        ),
        (DataValidationError::ListEmpty, "the list has no value"),
        (
            DataValidationError::ListValueEmpty { index: 2 },
            "the list value at index 2 is empty",
        ),
        (
            DataValidationError::ListValueComma { index: 3 },
            "the list value at index 3 holds a ',', which separates the values of a list",
        ),
        (
            DataValidationError::ListTooLong {
                units: 256,
                limit: 255,
            },
            "the list is 256 UTF-16 code units long with its commas, at most 255",
        ),
        (
            text(ValidationText::PromptTitle, 33, 32),
            "the title of the prompt is 33 UTF-16 code units long, at most 32",
        ),
        (
            text(ValidationText::Prompt, 256, 255),
            "the prompt message is 256 UTF-16 code units long, at most 255",
        ),
        (
            text(ValidationText::AlertTitle, 33, 32),
            "the title of the alert is 33 UTF-16 code units long, at most 32",
        ),
        (
            text(ValidationText::Alert, 225, 224),
            "the alert message is 225 UTF-16 code units long, at most 224",
        ),
        (
            DataValidationError::Formula {
                index: 1,
                error: RuleFormulaError::ArrayConstant,
            },
            "the formula at index 1 is refused: the formula of a rule cannot hold an array constant ({1,2})",
        ),
    ] {
        assert_eq!(error.to_string(), said);
    }
}
