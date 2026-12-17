//! The `border` of a `style`, read from JSON.

use super::color;
use crate::write::fields::{Object, OpFault};
use xlsx_graft_style::{Border, BorderSide, BorderStyle};

/// The keys the `border` object of a `style` op takes.
pub(in crate::write) const BORDER_KEYS: &[&str] = &[
    "left",
    "right",
    "top",
    "bottom",
    "diagonal",
    "diagonalUp",
    "diagonalDown",
];

/// The keys an edge object (`left`, `right`, `top`, `bottom` or `diagonal`) of the `border` of a `style` op takes.
pub(in crate::write) const BORDER_EDGE_KEYS: &[&str] = &["style", "color"];

/// What the `style` of a side may be, as written.
pub(in crate::write) const STYLES: [(&str, BorderStyle); 14] = [
    ("none", BorderStyle::None),
    ("thin", BorderStyle::Thin),
    ("medium", BorderStyle::Medium),
    ("dashed", BorderStyle::Dashed),
    ("dotted", BorderStyle::Dotted),
    ("thick", BorderStyle::Thick),
    ("double", BorderStyle::Double),
    ("hair", BorderStyle::Hair),
    ("mediumDashed", BorderStyle::MediumDashed),
    ("dashDot", BorderStyle::DashDot),
    ("mediumDashDot", BorderStyle::MediumDashDot),
    ("dashDotDot", BorderStyle::DashDotDot),
    ("mediumDashDotDot", BorderStyle::MediumDashDotDot),
    ("slantDashDot", BorderStyle::SlantDashDot),
];

/// The border `object` states.
pub(super) fn read(object: &Object<'_>) -> Result<Border, OpFault> {
    object.only(BORDER_KEYS)?;
    Ok(Border {
        left: side(object, "left")?,
        right: side(object, "right")?,
        top: side(object, "top")?,
        bottom: side(object, "bottom")?,
        diagonal: side(object, "diagonal")?,
        diagonal_up: object.boolean("diagonalUp")?,
        diagonal_down: object.boolean("diagonalDown")?,
    })
}

/// The side `key` of `parent`, if it is there; its `style` is needed.
fn side(parent: &Object<'_>, key: &str) -> Result<Option<BorderSide>, OpFault> {
    parent
        .object(key)?
        .map(|object| {
            object.only(BORDER_EDGE_KEYS)?;
            Ok(BorderSide {
                style: object.need("style", object.enumerated("style", &STYLES)?)?,
                color: color::read(&object, "color")?,
            })
        })
        .transpose()
}

#[cfg(test)]
mod tests;
