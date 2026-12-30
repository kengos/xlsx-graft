//! Properties of a number of the ops written as any decimal JSON allows: a
//! `cell` op and a `rows` op store the `f64` that `str::parse` of the standard
//! library gives for its text, bit for bit, and refuse as `malformed` the one
//! it gives infinity for. The two exceptions of the engine hold: an integer of
//! the 64-bit range past 2^53 is `inexact_integer`, and a zero is stored as
//! `0`, whatever its sign.

use super::numbers::values;
use super::{CREATE, ops};
use crate::support::{played, zip_entry};
use proptest::prelude::*;

const ADD: &str = r#"{"op":"addSheet","name":"A"}"#;
const SAVE: &str = r#"{"op":"save"}"#;

/// The bits of positive infinity: the bits of every finite number that is not
/// negative are below them.
const INFINITE: u64 = 0x7FF0_0000_0000_0000;

/// What the engine does with a decimal.
#[derive(Debug)]
enum Expected {
    /// An integer of at most 2^53, stored as this text.
    Integer(String),
    /// A floating point number.
    Float(f64),
    /// Refused, for this reason.
    Refused(&'static str),
}

/// What the engine is to do with `decimal`, a number of the JSON grammar.
fn expected(decimal: &str) -> Expected {
    // `-0` has no fraction and no exponent, and is a floating point zero.
    let integral = !decimal.contains(['.', 'e', 'E']) && decimal != "-0";
    let integer = integral.then(|| decimal.parse::<i128>().ok()).flatten();
    match integer {
        Some(integer) if (i128::from(i64::MIN)..=i128::from(u64::MAX)).contains(&integer) => {
            if integer.unsigned_abs() > 1 << 53 {
                Expected::Refused("inexact_integer")
            } else {
                Expected::Integer(integer.to_string())
            }
        }
        _ => {
            let number: f64 = decimal.parse().unwrap();
            if number.is_finite() {
                Expected::Float(number)
            } else {
                Expected::Refused("malformed")
            }
        }
    }
}

/// Whether the text of a `<v>` is what `expected` says.
fn stored(text: &str, expected: &Expected) -> bool {
    match expected {
        Expected::Integer(integer) => text == integer,
        Expected::Float(number) if *number == 0.0 => text == "0",
        Expected::Float(number) => text.parse::<f64>().unwrap().to_bits() == number.to_bits(),
        Expected::Refused(_) => false,
    }
}

/// Writes `decimal` with a `cell` op and with a `rows` op, and checks what is
/// stored, or why the op is refused.
fn check(decimal: &str) -> Result<(), TestCaseError> {
    let cell = format!(r#"{{"op":"cell","sheet":"A","at":"A1","value":{decimal}}}"#);
    let rows = format!(r#"{{"op":"rows","sheet":"A","rows":[{{"row":2,"cells":[{decimal}]}}]}}"#);
    let expected = expected(decimal);
    if let Expected::Refused(reason) = expected {
        for line in [&cell, &rows] {
            let (report, bytes) = played(&ops(&[CREATE, ADD, line, SAVE]), None);
            prop_assert_eq!(
                &report["diagnostics"][0]["args"]["reason"],
                reason,
                "{}: {}",
                decimal,
                report
            );
            prop_assert!(bytes.is_none());
        }
        return Ok(());
    }
    let (report, bytes) = played(&ops(&[CREATE, ADD, &cell, &rows, SAVE]), None);
    prop_assert_eq!(&report["ok"], true, "{}: {}", decimal, report);
    let sheet = zip_entry(&bytes.unwrap(), "xl/worksheets/sheet2.xml").unwrap();
    let texts = values(&sheet);
    prop_assert_eq!(texts.len(), 2);
    for text in texts {
        prop_assert!(
            stored(text, &expected),
            "{}: {} is not {:?}",
            decimal,
            text,
            expected
        );
    }
    Ok(())
}

/// A decimal number as the digits of an integer, its first not `0` unless it
/// is the only one, and the power of ten it is multiplied by.
#[derive(Debug, Clone)]
struct Exact {
    digits: Vec<u8>,
    exponent: i32,
}

impl Exact {
    /// The number halfway between the finite number of the bits `bits`, which
    /// is not negative, and the next one up (for `f64::MAX`, 2^1024).
    fn midpoint(bits: u64) -> Self {
        let fraction = bits & ((1 << 52) - 1);
        let biased = i32::try_from(bits >> 52).unwrap();
        // The number is `mantissa * 2^power`.
        let (mantissa, power) = match biased {
            0 => (fraction, -1_074),
            _ => (fraction | 1 << 52, biased - 1_075),
        };
        // The midpoint is `(2 * mantissa + 1) * 2^(power - 1)`, and
        // `2^-n` is `5^n * 10^-n`.
        let power = power - 1;
        let mut reversed: Vec<u8> = (2 * mantissa + 1)
            .to_string()
            .bytes()
            .rev()
            .map(|digit| digit - b'0')
            .collect();
        let factor = if power < 0 { 5 } else { 2 };
        for _ in 0..power.unsigned_abs() {
            let mut carry = 0;
            for digit in &mut reversed {
                let product = *digit * factor + carry;
                *digit = product % 10;
                carry = product / 10;
            }
            if carry > 0 {
                reversed.push(carry);
            }
        }
        reversed.reverse();
        Self {
            digits: reversed,
            exponent: power.min(0),
        }
    }

    /// A number a little above this one: `zeros` zeros and a `1` after its
    /// digits.
    fn above(mut self, zeros: usize) -> Self {
        self.digits.extend(std::iter::repeat_n(0, zeros));
        self.digits.push(1);
        self.exponent -= i32::try_from(zeros + 1).unwrap();
        self
    }

    /// A number a little below this one, which is not zero: one less in its
    /// last digit, and `nines` nines after it.
    fn below(mut self, nines: usize) -> Self {
        for digit in self.digits.iter_mut().rev() {
            if *digit > 0 {
                *digit -= 1;
                break;
            }
            *digit = 9;
        }
        if self.digits.len() > 1 && self.digits[0] == 0 {
            self.digits.remove(0);
        }
        self.digits.extend(std::iter::repeat_n(9, nines));
        self.exponent -= i32::try_from(nines).unwrap();
        self
    }

    /// The JSON text, with one digit before the point and an exponent.
    fn scientific(&self) -> String {
        let text: String = self.digits.iter().map(|&d| char::from(b'0' + d)).collect();
        let (first, rest) = text.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        let exponent = self.exponent + i32::try_from(rest.len()).unwrap();
        format!("{first}{point}{rest}e{exponent}")
    }
}

/// Digits: a few of any, or a long run of one (zeros, or nines).
fn run() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => "[0-9]{1,20}",
        1 => (1..400_usize).prop_map(|count| "0".repeat(count)),
        1 => (1..40_usize).prop_map(|count| "9".repeat(count)),
    ]
}

/// Any number of the JSON grammar, with an exponent from -380 to 319 or none.
fn decimal() -> impl Strategy<Value = String> {
    let integer = prop_oneof![
        1 => Just("0".to_owned()),
        4 => ("[1-9]", prop::collection::vec(run(), 0..3))
            .prop_map(|(first, rest)| first + &rest.concat()),
    ];
    let fraction = prop::option::of(prop::collection::vec(run(), 1..4));
    let exponent = prop::option::of((
        prop::sample::select(&["e", "E"][..]),
        -380..=319_i32,
        any::<bool>(),
    ));
    (any::<bool>(), integer, fraction, exponent).prop_map(
        |(negative, integer, fraction, exponent)| {
            let mut text = if negative {
                "-".to_owned()
            } else {
                String::new()
            };
            text += &integer;
            if let Some(fraction) = fraction {
                text = text + "." + &fraction.concat();
            }
            if let Some((e, exponent, plus)) = exponent {
                let plus = if plus && exponent >= 0 { "+" } else { "" };
                text = format!("{text}{e}{plus}{exponent}");
            }
            text
        },
    )
}

/// The midpoint of two neighbouring numbers, or a number just beside it,
/// of either sign.
fn near_midpoint() -> impl Strategy<Value = String> {
    let bits = prop_oneof![
        4 => 0..INFINITE,
        // Subnormal numbers and the smallest normal ones.
        1 => 0..1_u64 << 53,
        // The sizes a workbook holds, 2^-20 to 2^63.
        2 => 1_003_u64 << 52..1_086 << 52,
        // The ends of the range and each side of a power of two.
        1 => (0..2_047_u64, 0..3_u64)
            .prop_map(|(exponent, step)| (exponent << 52).saturating_sub(1) + step),
        1 => Just(INFINITE - 1),
    ];
    (bits, 0..3_u8, 0..40_usize, any::<bool>()).prop_map(|(bits, side, length, negative)| {
        let midpoint = Exact::midpoint(bits);
        let exact = match side {
            0 => midpoint,
            1 => midpoint.above(length),
            _ => midpoint.below(length),
        };
        let sign = if negative { "-" } else { "" };
        format!("{sign}{}", exact.scientific())
    })
}

proptest! {
    #[test]
    fn a_decimal_is_stored_as_the_standard_library_reads_it(
        decimal in prop_oneof![decimal(), near_midpoint()],
    ) {
        check(&decimal)?;
    }
}

#[test]
fn the_decimals_at_the_edges_are_stored_as_the_standard_library_reads_them() {
    // Halfway between the largest subnormal number and the smallest normal
    // one, of more than 700 digits.
    let long = Exact::midpoint((1 << 52) - 1);
    assert!(long.digits.len() > 700, "{}", long.digits.len());
    let decimals = [
        "9007199254740993.00000000000000000000000001",
        "2.2250738585072011e-308",
        "1.7976931348623158e308",
        "1.7976931348623159e308",
        "2.4703282292062328e-324",
        "9007199254740992",
        "9007199254740993",
        "-9223372036854775809",
        "18446744073709551616",
        "-0",
        "-0.0e319",
    ];
    for decimal in decimals.map(str::to_owned).into_iter().chain([
        long.scientific(),
        long.clone().above(0).scientific(),
        long.below(0).scientific(),
    ]) {
        check(&decimal).unwrap();
    }
    assert!(matches!(
        expected("1.7976931348623159e308"),
        Expected::Refused("malformed")
    ));
}
