//! A cell's ISO 8601 date-time (`t="d"`) in the three forms §18.17.4
//! allows: a calendar date, a time of day, or both joined by `T`.

use crate::ValueError;
use crate::clock::{DAY_MS, Date, DateTime, Elapsed, Time};

impl Date {
    /// The date of ISO 8601 text `YYYY-MM-DD`.
    ///
    /// # Errors
    ///
    /// [`ValueError::Form`] for text not in that form; [`ValueError::Range`]
    /// for a month or day the calendar does not have (month 13, 02-30) or
    /// year 0.
    pub fn from_iso(text: &str) -> Result<Self, ValueError> {
        Date::from_day(day(text.as_bytes())?).ok_or(ValueError::Range)
    }
}

impl Time {
    /// The time of day of ISO 8601 text `hh:mm`, `hh:mm:ss` or
    /// `hh:mm:ss.s…`, the seconds rounded to the millisecond. A time that
    /// rounds up to midnight wraps to 00:00:00.000: `23:59:59.9995` is
    /// `00:00:00.000`.
    ///
    /// # Errors
    ///
    /// [`ValueError::Form`] for text not in one of those forms, a time zone
    /// included; [`ValueError::Range`] for a field the clock does not have
    /// (hour 24, second 60).
    pub fn from_iso(text: &str) -> Result<Self, ValueError> {
        Time::from_ms(clock(text.as_bytes())?).ok_or(ValueError::Range)
    }
}

impl Elapsed {
    /// The elapsed time of the text `h…:mm`, `h…:mm:ss` or `h…:mm:ss.s…`,
    /// the form of a `[h]:mm:ss` format: the hours are 1 to 8 digits and
    /// may be 24 or more (`36:15:00` is a day and 12 hours 15 minutes), the
    /// minutes and seconds are two digits each. The seconds are rounded to
    /// the millisecond, half up, as [`Time::from_iso`] does.
    ///
    /// # Errors
    ///
    /// [`ValueError::Form`] for text not in one of those forms (a sign, a
    /// time zone, 9 or more hour digits, no hours); [`ValueError::Range`]
    /// for minutes or seconds past 59.
    pub fn from_clock_text(text: &str) -> Result<Self, ValueError> {
        let (whole, fraction) = split_fraction(text.as_bytes());
        let colon = whole
            .iter()
            .position(|&b| b == b':')
            .ok_or(ValueError::Form)?;
        let (hours, rest) = whole.split_at(colon);
        if hours.is_empty() || hours.len() > 8 {
            return Err(ValueError::Form);
        }
        let hour = number(hours)?;
        let (minute, second) = match *rest {
            [b':', m1, m2] if fraction.is_none() => (number(&[m1, m2])?, 0),
            [b':', m1, m2, b':', s1, s2] => (number(&[m1, m2])?, number(&[s1, s2])?),
            _ => return Err(ValueError::Form),
        };
        if minute > 59 || second > 59 {
            return Err(ValueError::Range);
        }
        // At most 8 digits of hours, so far inside an i64 of milliseconds.
        let ms = ((hour * 60 + minute) * 60 + second) * 1000 + fraction_ms(fraction)?;
        Elapsed::from_ms(ms).ok_or(ValueError::Range)
    }
}

impl DateTime {
    /// The date and time of day of ISO 8601 text `YYYY-MM-DDThh:mm`,
    /// `YYYY-MM-DDThh:mm:ss` or `YYYY-MM-DDThh:mm:ss.s…`, the seconds
    /// rounded to the millisecond.
    ///
    /// # Errors
    ///
    /// [`ValueError::Form`] for text not in one of those forms, a time zone
    /// included; [`ValueError::Range`] for a field the calendar or the clock
    /// does not have, year 0, or a date-time rounded past
    /// 9999-12-31T23:59:59.999.
    pub fn from_iso(text: &str) -> Result<Self, ValueError> {
        let bytes = text.as_bytes();
        if bytes.get(10) != Some(&b'T') {
            return Err(ValueError::Form);
        }
        let (date, time) = bytes.split_at(10);
        // A day to 9999-12-31 and a clock to a day are far inside an i64 of
        // milliseconds.
        let ms = day(date)? * DAY_MS + clock(time.get(1..).unwrap_or_default())?;
        DateTime::from_ms(ms).ok_or(ValueError::Range)
    }
}

/// The day of `YYYY-MM-DD`, from 0001-01-01.
fn day(bytes: &[u8]) -> Result<i64, ValueError> {
    let [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = *bytes else {
        return Err(ValueError::Form);
    };
    let year = number(&[y1, y2, y3, y4])?;
    let month = number(&[m1, m2])?;
    let day = number(&[d1, d2])?;
    Date::day_of(year, month, day).ok_or(ValueError::Range)
}

/// The milliseconds from midnight of `hh:mm`, `hh:mm:ss` or
/// `hh:mm:ss.s…`, rounded half up at the fourth decimal of the second:
/// 23:59:59.9995 is a day.
fn clock(bytes: &[u8]) -> Result<i64, ValueError> {
    let (whole, fraction) = split_fraction(bytes);
    let (hour, minute, second) = match *whole {
        [h1, h2, b':', m1, m2] if fraction.is_none() => (number(&[h1, h2])?, number(&[m1, m2])?, 0),
        [h1, h2, b':', m1, m2, b':', s1, s2] => {
            (number(&[h1, h2])?, number(&[m1, m2])?, number(&[s1, s2])?)
        }
        _ => return Err(ValueError::Form),
    };
    if hour > 23 || minute > 59 || second > 59 {
        return Err(ValueError::Range);
    }
    Ok(((hour * 60 + minute) * 60 + second) * 1000 + fraction_ms(fraction)?)
}

/// `bytes` split at its first `.`: the text before it, and the text after
/// it (`None` without a `.`).
fn split_fraction(bytes: &[u8]) -> (&[u8], Option<&[u8]>) {
    match bytes.iter().position(|&b| b == b'.') {
        Some(dot) => (
            bytes.get(..dot).unwrap_or_default(),
            Some(bytes.get(dot + 1..).unwrap_or_default()),
        ),
        None => (bytes, None),
    }
}

/// The milliseconds of the decimals after a second's `.`, 0 without them.
fn fraction_ms(fraction: Option<&[u8]>) -> Result<i64, ValueError> {
    match fraction {
        Some(digits) => thousandths(digits),
        None => Ok(0),
    }
}

/// The decimals of a second as whole milliseconds, rounded half up: 0 to
/// 1000.
fn thousandths(digits: &[u8]) -> Result<i64, ValueError> {
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(ValueError::Form);
    }
    let mut padded = [b'0'; 4];
    for (slot, &digit) in padded.iter_mut().zip(digits) {
        *slot = digit;
    }
    let [a, b, c, d] = padded;
    Ok(number(&[a, b, c])? + i64::from(d >= b'5'))
}

/// The value of ASCII digits, a few at most.
fn number(digits: &[u8]) -> Result<i64, ValueError> {
    digits.iter().try_fold(0, |value, &digit| {
        if digit.is_ascii_digit() {
            Ok(value * 10 + i64::from(digit - b'0'))
        } else {
            Err(ValueError::Form)
        }
    })
}

#[cfg(test)]
mod tests;
