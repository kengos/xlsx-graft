//! The floating point numbers of the ops, from the JSON to the XML: each is
//! the `f64` nearest to its decimal, bit for bit, in a cell, a formula's
//! result, a height, a width, a font size and a tint. The text written is read
//! back with the standard library's parser, not with `serde_json`.

use super::{CREATE, written};
use crate::support::zip_entry;
use std::fmt::Write as _;

const ADD: &str = r#"{"op":"addSheet","name":"A"}"#;
const SAVE: &str = r#"{"op":"save"}"#;

/// The most numbers of the sample one `rows` op holds, which keeps its line
/// under `maxOpsLineBytes`: a number written without an exponent has up to
/// about 1,100 characters.
const PER_LINE: usize = 200;

/// The first sheet of the workbook the session `lines` makes.
fn sheet(lines: &[&str]) -> String {
    let bytes = written(&[&[CREATE, ADD], lines, &[SAVE]].concat(), None);
    zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap()
}

/// The text of each `<v>` of `sheet`, in order.
pub(super) fn values(sheet: &str) -> Vec<&str> {
    (sheet.split("<v>").skip(1))
        .map(|after| after.split_once("</v>").unwrap().0)
        .collect()
}

/// The next number of a `SplitMix64` generator, whose state is `state`.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut bits = *state;
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    bits ^ (bits >> 31)
}

/// The numbers written and read back, the same on every run: any bit
/// pattern, subnormal numbers, numbers of the sizes a workbook holds, each
/// power of two with the number before it and the number after it, and the
/// ends of the range. A zero is not one of them: `<v>` holds no sign of it.
fn sample() -> Vec<f64> {
    const FRACTION: u64 = (1 << 52) - 1;
    let mut state = 20_261_230;
    let mut bits = vec![1, f64::MAX.to_bits(), f64::MIN.to_bits()];
    for _ in 0..1_500 {
        bits.push(next(&mut state));
        bits.push(next(&mut state) & (FRACTION | 1 << 63));
        // An exponent from 2^-20 to 2^43.
        let exponent = 1_003 + next(&mut state) % 64;
        bits.push(exponent << 52 | next(&mut state) & FRACTION);
    }
    let powers = (0..52).map(|bit| 1 << bit);
    for power in powers.chain((1..2_047).map(|exponent| exponent << 52)) {
        bits.extend([power - 1, power, power + 1]);
    }
    (bits.into_iter().map(f64::from_bits))
        .filter(|number| number.is_finite() && *number != 0.0)
        .collect()
}

#[test]
fn a_number_of_16_or_17_digits_is_written_as_it_is_given() {
    let numbers = "9508.400000000001,0.36239870041058203,230096.33333333334";
    let mut lines = Vec::new();
    for (row, number) in (1..).zip(numbers.split(',')) {
        lines.push(format!(
            r#"{{"op":"cell","sheet":"A","at":"A{row}","value":{number}}}"#
        ));
    }
    lines.push(format!(
        r#"{{"op":"rows","sheet":"A","rows":[{{"row":4,"cells":[{numbers}]}}]}}"#
    ));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let once: Vec<&str> = numbers.split(',').collect();
    assert_eq!(values(&sheet(&lines)), [&once[..], &once[..]].concat());
}

#[test]
fn every_number_of_the_sample_is_written_bit_for_bit() {
    let sample = sample();
    let mut lines = Vec::new();
    for numbers in sample.chunks(PER_LINE) {
        let mut line = r#"{"op":"rows","sheet":"A","rows":["#.to_owned();
        for number in numbers {
            // Without an exponent, and a fraction so that it is no integer.
            let plain = format!("{number}");
            let point = if plain.contains('.') { "" } else { ".0" };
            write!(
                line,
                r#"{{"cells":[{number:e},{{"number":{plain}{point}}},{{"formula":"1+1","result":{number:e}}}]}},"#
            )
            .unwrap();
        }
        line.pop();
        line.push_str("]}");
        lines.push(line);
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let sheet = sheet(&lines);
    let texts = values(&sheet);
    assert_eq!(texts.len(), 3 * sample.len());
    let mut wrong = Vec::new();
    for (number, texts) in sample.iter().zip(texts.chunks(3)) {
        for text in texts {
            if text.parse::<f64>().unwrap().to_bits() != number.to_bits() {
                wrong.push((format!("{number:e}"), *text));
            }
        }
    }
    let first = &wrong[..wrong.len().min(5)];
    assert!(
        wrong.is_empty(),
        "{} of {}: {first:?}",
        wrong.len(),
        texts.len()
    );
}

#[test]
fn a_decimal_between_two_numbers_is_the_nearest_and_a_tie_is_the_even_one() {
    for (decimal, expected) in [
        ("9007199254740993.0", "9007199254740992"),
        (
            "9007199254740993.00000000000000000000000001",
            "9007199254740994",
        ),
        ("9007199254740995.0", "9007199254740996"),
        (
            "0.1000000000000000055511151231257827021181583404541015625",
            "0.1",
        ),
        ("2.2250738585072011e-308", "2.225073858507201E-308"),
        ("1.7976931348623158e308", "1.7976931348623157E+308"),
        ("2.4703282292062328e-324", "5E-324"),
    ] {
        let line = format!(r#"{{"op":"cell","sheet":"A","at":"A1","value":{decimal}}}"#);
        assert_eq!(values(&sheet(&[&line])), [expected], "{decimal}");
    }
}

#[test]
fn the_sizes_and_the_tint_of_the_ops_are_written_as_they_are_given() {
    let bytes = written(
        &[
            r#"{"op":"create","default":{"font":{"name":"Arial","size":10.739910333096159},"rowHeight":38.899192506073604}}"#,
            ADD,
            r#"{"op":"style","name":"s","font":{"size":10.518708028656015,"color":{"theme":1,"tint":0.39660883317322315}}}"#,
            r#"{"op":"columnWidth","sheet":"A","columns":"A","width":31.763812281598682}"#,
            r#"{"op":"rows","sheet":"A","rows":[{"height":11.342822950739185,"cells":[{"value":"a","style":"s"}]}]}"#,
            SAVE,
        ],
        None,
    );
    let sheet = zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap();
    for attribute in [
        r#"defaultRowHeight="38.899192506073604""#,
        r#"width="31.763812281598682""#,
        r#"ht="11.342822950739185""#,
    ] {
        assert!(sheet.contains(attribute), "{attribute}: {sheet}");
    }
    let styles = zip_entry(&bytes, "xl/styles.xml").unwrap();
    for attribute in [
        r#"<sz val="10.739910333096159"/>"#,
        r#"<sz val="10.518708028656015"/>"#,
        r#"tint="0.39660883317322315""#,
    ] {
        assert!(styles.contains(attribute), "{attribute}: {styles}");
    }
}

#[test]
fn a_row_height_op_is_written_as_it_is_given() {
    let input = written(&[CREATE, ADD, SAVE], None);
    let bytes = written(
        &[
            r#"{"op":"open"}"#,
            r#"{"op":"rowHeight","sheet":"A","row":2,"height":31.936384480053178}"#,
            SAVE,
        ],
        Some(&input),
    );
    let sheet = zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap();
    assert!(sheet.contains(r#"ht="31.936384480053178""#), "{sheet}");
}
