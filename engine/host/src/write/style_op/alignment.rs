//! The `alignment` of a `style`, read from JSON.

use super::out_of_range;
use crate::write::fields::{Object, OpFault};
use xlsx_graft_style::{Alignment, HorizontalAlignment, VerticalAlignment};

/// The keys the `alignment` object of a `style` op takes.
pub(in crate::write) const ALIGNMENT_KEYS: &[&str] = &[
    "horizontal",
    "vertical",
    "wrapText",
    "shrinkToFit",
    "indent",
    "textRotation",
];

/// What `horizontal` may be, as written.
pub(in crate::write) const HORIZONTALS: [(&str, HorizontalAlignment); 8] = [
    ("general", HorizontalAlignment::General),
    ("left", HorizontalAlignment::Left),
    ("center", HorizontalAlignment::Center),
    ("right", HorizontalAlignment::Right),
    ("fill", HorizontalAlignment::Fill),
    ("justify", HorizontalAlignment::Justify),
    ("centerContinuous", HorizontalAlignment::CenterContinuous),
    ("distributed", HorizontalAlignment::Distributed),
];

/// What `vertical` may be, as written.
pub(in crate::write) const VERTICALS: [(&str, VerticalAlignment); 5] = [
    ("top", VerticalAlignment::Top),
    ("center", VerticalAlignment::Center),
    ("bottom", VerticalAlignment::Bottom),
    ("justify", VerticalAlignment::Justify),
    ("distributed", VerticalAlignment::Distributed),
];

/// The alignment `object` states: an `indent` of 0 to 4294967295 and a
/// `textRotation` of 0 to 180 degrees, or 255 for stacked text.
pub(super) fn read(object: &Object<'_>) -> Result<Alignment, OpFault> {
    object.only(ALIGNMENT_KEYS)?;
    let indent = object
        .whole("indent")?
        .map(|indent| {
            u32::try_from(indent).map_err(|_| out_of_range(object, "indent", "0 to 4294967295"))
        })
        .transpose()?;
    let rotation = object
        .whole("textRotation")?
        .map(|degrees| {
            u8::try_from(degrees)
                .ok()
                .filter(|degrees| *degrees <= 180 || *degrees == 255)
                .ok_or_else(|| out_of_range(object, "textRotation", "0 to 180, or 255"))
        })
        .transpose()?;
    Ok(Alignment {
        horizontal: object.enumerated("horizontal", &HORIZONTALS)?,
        vertical: object.enumerated("vertical", &VERTICALS)?,
        wrap_text: object.boolean("wrapText")?,
        shrink_to_fit: object.boolean("shrinkToFit")?,
        indent,
        text_rotation: rotation,
    })
}

#[cfg(test)]
mod tests;
