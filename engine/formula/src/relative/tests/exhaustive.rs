//! Every formula of up to five parts: when `RelativeFormula` reads one that is
//! a correct formula, the text it shifts is the text that a reader written for
//! this test shifts.
//!
//! A text that the reader rejects ([`reader::Why`]) is left out: no correct
//! formula has it, and `RelativeFormula` is not required to refuse it.

mod reader;

use super::shifted;
use reader::shift_by_one;

const PARTS: [&str; 14] = [
    "A", "A1", "S", "1", ":", "!", "(", ")", " ", "[1]", "'S 1'", "|", "#", ".",
];

/// Each text made of one to five parts, parts repeated.
fn texts() -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut from = 0;
    for _ in 0..5 {
        let to = texts.len();
        for at in from..to {
            for part in PARTS {
                let text = format!("{}{part}", texts[at]);
                texts.push(text);
            }
        }
        from = to;
    }
    texts.split_off(1)
}

#[test]
fn each_correct_formula_of_five_parts_that_is_read_is_shifted_as_a_second_reader_shifts_it() {
    let mut compared = 0;
    let mut differences = Vec::new();
    for text in texts() {
        let Ok(out) = shifted(&text, 1, 1) else {
            continue;
        };
        let Ok(expected) = shift_by_one(&text) else {
            continue;
        };
        compared += 1;
        if out != expected && differences.len() < 20 {
            differences.push((text, out, expected));
        }
    }
    assert_eq!(differences, []);
    // The number of texts both read, so that a change which makes either one
    // read fewer of them does not go unnoticed.
    assert_eq!(compared, 10832);
}
