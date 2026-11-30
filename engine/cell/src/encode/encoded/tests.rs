//! Tests for `EncodedCell`: the element written with a prefix, the value
//! refused by `new`, and a failing writer.

use super::EncodedCell;
use crate::encode::Written;
use crate::encode::tests::Short;
use crate::{CellError, CellRef, CellValue, DateSystem, ErrorValue};

/// A1.
fn a1() -> CellRef {
    CellRef::new(1, 1).unwrap()
}

/// `value` held, and written as A1 with `style` and `prefix`.
fn written(value: &CellValue<'_>, style: Option<u32>, prefix: &str) -> (String, Written) {
    let (cell, whole) = EncodedCell::new(value, a1(), DateSystem::Compatibility1900).unwrap();
    let mut out = Vec::new();
    cell.write(&mut out, a1(), style, prefix).unwrap();
    (String::from_utf8(out).unwrap(), whole)
}

#[test]
fn each_element_takes_the_prefix() {
    let text = CellValue::String(" a<b ");
    assert_eq!(
        written(&text, Some(2), "x:").0,
        r#"<x:c r="A1" s="2" t="inlineStr"><x:is><x:t xml:space="preserve"> a&lt;b </x:t></x:is></x:c>"#
    );
    assert_eq!(
        written(&CellValue::String("a"), None, "x:").0,
        r#"<x:c r="A1" t="inlineStr"><x:is><x:t>a</x:t></x:is></x:c>"#
    );
    assert_eq!(
        written(&CellValue::Integer(5), Some(0), "x:").0,
        r#"<x:c r="A1"><x:v>5</x:v></x:c>"#
    );
    assert_eq!(
        written(&CellValue::Error(ErrorValue::NotAvailable), None, "x:").0,
        r##"<x:c r="A1" t="e"><x:v>#N/A</x:v></x:c>"##
    );
    assert_eq!(
        written(&CellValue::Empty, Some(3), "x:").0,
        r#"<x:c r="A1" s="3"/>"#
    );
}

#[test]
fn no_prefix_writes_the_names_as_they_are() {
    assert_eq!(
        written(&CellValue::Bool(true), None, "").0,
        r#"<c r="A1" t="b"><v>1</v></c>"#
    );
}

#[test]
fn a_cut_string_is_reported_and_held_cut() {
    let long = "a".repeat(32_768);
    let (xml, whole) = written(&CellValue::String(&long), None, "x:");
    assert_eq!(whole, Written::Truncated);
    assert_eq!(xml.matches('a').count(), 32_767);
}

#[test]
fn a_value_a_cell_cannot_hold_is_refused() {
    let system = DateSystem::Compatibility1900;
    assert!(matches!(
        EncodedCell::new(&CellValue::Number(f64::NAN), a1(), system),
        Err(CellError::NotFinite)
    ));
    assert!(matches!(
        EncodedCell::new(&CellValue::Integer(i64::MAX), a1(), system),
        Err(CellError::InexactInteger)
    ));
}

#[test]
fn a_failing_writer_is_an_error_at_every_length() {
    let value = CellValue::String("ab");
    let (cell, _) = EncodedCell::new(&value, a1(), DateSystem::Compatibility1900).unwrap();
    let whole = written(&value, None, "x:").0.len();
    for room in 0..whole {
        let mut out = Short { room };
        assert!(cell.write(&mut out, a1(), None, "x:").is_err(), "{room}");
    }
}
