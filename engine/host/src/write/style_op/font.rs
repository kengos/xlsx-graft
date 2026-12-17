//! The `font` of a `style`, read from JSON.

use super::{color, out_of_range, xml_text};
use crate::write::fields::{Object, OpFault};
use xlsx_graft_style::{Font, Underline, VerticalAlign};

/// The keys the `font` object of a `style` op takes.
pub(in crate::write) const FONT_KEYS: &[&str] = &[
    "name",
    "size",
    "bold",
    "italic",
    "strike",
    "underline",
    "color",
    "verticalAlign",
];

/// What `underline` may be, as written.
pub(in crate::write) const UNDERLINES: [(&str, Underline); 5] = [
    ("none", Underline::None),
    ("single", Underline::Single),
    ("double", Underline::Double),
    ("singleAccounting", Underline::SingleAccounting),
    ("doubleAccounting", Underline::DoubleAccounting),
];

/// What `verticalAlign` may be, as written.
pub(in crate::write) const ALIGNS: [(&str, VerticalAlign); 3] = [
    ("baseline", VerticalAlign::Baseline),
    ("superscript", VerticalAlign::Superscript),
    ("subscript", VerticalAlign::Subscript),
];

/// What a font name that is refused says.
const NAME_RANGE: &str = "a name of one or more characters XML 1.0 can hold";

/// The font `object` states: a `size` is 1 to 409, a `name` is not empty and
/// holds only characters XML 1.0 can hold.
pub(super) fn read(object: &Object<'_>) -> Result<Font, OpFault> {
    object.only(FONT_KEYS)?;
    let name = xml_text(object, "name", NAME_RANGE)?;
    let size = object.number("size")?;
    if size.is_some_and(|size| !(1.0..=409.0).contains(&size)) {
        return Err(out_of_range(object, "size", "1 to 409"));
    }
    Ok(Font {
        name,
        size,
        bold: object.boolean("bold")?,
        italic: object.boolean("italic")?,
        strike: object.boolean("strike")?,
        underline: object.enumerated("underline", &UNDERLINES)?,
        color: color::read(object, "color")?,
        vertical_align: object.enumerated("verticalAlign", &ALIGNS)?,
    })
}

#[cfg(test)]
mod tests;
