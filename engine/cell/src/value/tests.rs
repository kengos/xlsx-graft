//! Tests for `ErrorValue::from_text`, which reads the text `text()` writes.

use crate::ErrorValue;

const ALL: [(&str, ErrorValue); 8] = [
    ("#NULL!", ErrorValue::Null),
    ("#DIV/0!", ErrorValue::DivZero),
    ("#VALUE!", ErrorValue::Value),
    ("#REF!", ErrorValue::Ref),
    ("#NAME?", ErrorValue::Name),
    ("#NUM!", ErrorValue::Num),
    ("#N/A", ErrorValue::NotAvailable),
    ("#GETTING_DATA", ErrorValue::GettingData),
];

#[test]
fn each_error_value_is_read_from_its_text() {
    for (text, expected) in ALL {
        assert_eq!(ErrorValue::from_text(text), Some(expected), "{text}");
    }
}

#[test]
fn the_text_of_each_error_value_reads_back_as_the_same_error_value() {
    for (text, expected) in ALL {
        assert_eq!(expected.text(), text);
        assert_eq!(ErrorValue::from_text(expected.text()), Some(expected));
    }
}

#[test]
fn text_that_is_not_exactly_an_error_value_is_none() {
    for text in [
        "",
        "#n/a",
        "#N/A ",
        " #N/A",
        "N/A",
        "#NULL",
        "#DIV/0",
        "#GETTING_DATA!",
    ] {
        assert_eq!(ErrorValue::from_text(text), None, "{text:?}");
    }
}
