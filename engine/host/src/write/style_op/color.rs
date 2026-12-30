//! A color of a `style`, read from JSON: a string `#RRGGBB`, or an object that
//! names a color of the workbook's theme.

use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::Color;

/// The keys a theme color object of a `style` op takes.
pub(in crate::write) const THEME_COLOR_KEYS: &[&str] = &["theme", "tint"];

/// How an RGB color is written.
const FORM: &str = "#RRGGBB";

/// The color `key` of `parent` holds, if it is there: a string is an opaque
/// RGB color (`not_color` when it is not `#` and six hex digits) and an object
/// is a theme color.
pub(in crate::write) fn read(parent: &Object<'_>, key: &str) -> Result<Option<Color>, OpFault> {
    let at = parent.child(key);
    match parent.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => rgb(text)
            .map(Some)
            .ok_or_else(|| OpFault::at(OpReason::NotColor, &at, FORM)),
        Some(Value::Object(_)) => parent.object(key)?.map(|object| theme(&object)).transpose(),
        Some(_) => Err(OpFault::at(
            OpReason::WrongType,
            &at,
            "a string or an object",
        )),
    }
}

/// `#RRGGBB` (digits of either case) as the ARGB color of alpha `FF`.
fn rgb(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#').filter(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })?;
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some(Color::Rgb([0xFF, red, green, blue]))
}

/// The theme color `theme` (0 to 11) of an object, lightened or darkened by
/// its `tint` (-1 to 1) when it has one.
fn theme(object: &Object<'_>) -> Result<Color, OpFault> {
    object.only(THEME_COLOR_KEYS)?;
    let index = object.need("theme", object.whole("theme")?)?;
    let tint = object.number("tint")?;
    let range = |key: &str, hint: &str| OpFault::at(OpReason::OutOfRange, &object.child(key), hint);
    let index = u32::try_from(index)
        .ok()
        .filter(|index| *index <= 11)
        .ok_or_else(|| range("theme", "0 to 11"))?;
    if tint.is_some_and(|tint| !(-1.0..=1.0).contains(&tint)) {
        return Err(range("tint", "-1 to 1"));
    }
    Ok(Color::Theme { index, tint })
}

#[cfg(test)]
mod tests;
