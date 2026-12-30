//! Floating point numbers through `write` and back through `read --format
//! json`: each is printed as the same number, bit for bit.

use crate::write::run_with;
use crate::{run, stderr, stdout};

/// The numbers `read` prints for a workbook `write` made of `numbers`, one a
/// row in column A, as the text of the JSON.
fn read_back(numbers: &[&str]) -> Vec<String> {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let out = out.to_str().unwrap();
    let rows: Vec<String> = (numbers.iter())
        .map(|number| format!(r#"{{"cells":[{number}]}}"#))
        .collect();
    let ops = format!(
        "{{\"op\":\"create\"}}\n{{\"op\":\"addSheet\",\"name\":\"A\"}}\n{{\"op\":\"rows\",\"sheet\":\"A\",\"rows\":[{}]}}\n{{\"op\":\"save\"}}\n",
        rows.join(",")
    );
    let written = run_with(&["write", "--output", out], &ops);
    assert_eq!(written.status.code(), Some(0), "{}", stderr(&written));
    let read = run(&["read", out, "--format", "json"]);
    assert_eq!(read.status.code(), Some(0), "{}", stderr(&read));
    // The text is taken from the line, so that no JSON parser rounds it.
    (stdout(&read).lines())
        .filter_map(|line| line.split_once(r#""type":"number","value":"#))
        .map(|(_, after)| after.split_once('}').unwrap().0.to_owned())
        .collect()
}

#[test]
fn a_number_of_16_or_17_digits_reads_back_as_it_was_given() {
    let numbers = [
        "9508.400000000001",
        "0.36239870041058203",
        "230096.33333333334",
        "-9508.400000000001",
    ];
    assert_eq!(read_back(&numbers), numbers);
}

#[test]
fn the_smallest_and_the_largest_numbers_read_back_bit_for_bit() {
    let numbers = [
        5e-324,
        1.234_567_890_123_46e-310,
        2.225_073_858_507_201e-308,
        f64::MIN_POSITIVE,
        7.038_531e-26,
        1.234_567_890_123_456_7e100,
        f64::MAX,
        f64::MIN,
    ];
    let texts: Vec<String> = numbers.iter().map(|n| format!("{n:e}")).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let read: Vec<u64> = (read_back(&texts).iter())
        .map(|text| text.parse::<f64>().unwrap().to_bits())
        .collect();
    assert_eq!(read, numbers.map(f64::to_bits));
}
