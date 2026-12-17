//! The `fill` of a `style`, read from JSON.

use super::color;
use crate::write::fields::{Object, OpFault};
use xlsx_graft_style::{Fill, PatternType};

/// The keys the `fill` object of a `style` op takes.
pub(in crate::write) const FILL_KEYS: &[&str] = &["pattern", "foreground", "background"];

/// What `pattern` may be, as written.
pub(in crate::write) const PATTERNS: [(&str, PatternType); 19] = [
    ("none", PatternType::None),
    ("solid", PatternType::Solid),
    ("mediumGray", PatternType::MediumGray),
    ("darkGray", PatternType::DarkGray),
    ("lightGray", PatternType::LightGray),
    ("darkHorizontal", PatternType::DarkHorizontal),
    ("darkVertical", PatternType::DarkVertical),
    ("darkDown", PatternType::DarkDown),
    ("darkUp", PatternType::DarkUp),
    ("darkGrid", PatternType::DarkGrid),
    ("darkTrellis", PatternType::DarkTrellis),
    ("lightHorizontal", PatternType::LightHorizontal),
    ("lightVertical", PatternType::LightVertical),
    ("lightDown", PatternType::LightDown),
    ("lightUp", PatternType::LightUp),
    ("lightGrid", PatternType::LightGrid),
    ("lightTrellis", PatternType::LightTrellis),
    ("gray125", PatternType::Gray125),
    ("gray0625", PatternType::Gray0625),
];

/// The pattern fill `object` states; its `pattern` is needed.
pub(super) fn read(object: &Object<'_>) -> Result<Fill, OpFault> {
    object.only(FILL_KEYS)?;
    let pattern = object.need("pattern", object.enumerated("pattern", &PATTERNS)?)?;
    Ok(Fill::Pattern {
        pattern,
        foreground: color::read(object, "foreground")?,
        background: color::read(object, "background")?,
    })
}

#[cfg(test)]
mod tests;
