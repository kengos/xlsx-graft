//! The `style` op read from JSON: `{"op":"style","name":…}` with the groups
//! `font`, `fill`, `border`, `numberFormat`, `alignment` and `protection`, each
//! of which states what the [`Style`] changes. Each value is checked against
//! the range its key takes, with the place of the key in the op, so a fault is
//! reported where it is written.

use super::fields::{Object, OpFault};
use super::op::Raw;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::{Protection, Style};
use xlsx_graft_xml::is_xml_char;

mod alignment;
mod border;
pub(in crate::write) mod color;
mod fill;
mod font;

// The lists of keys the groups of a `style` take, for the tests that compare
// them with the JSON Schema of the ops.
#[cfg(test)]
pub(in crate::write) use alignment::ALIGNMENT_KEYS;
#[cfg(test)]
pub(in crate::write) use border::{BORDER_EDGE_KEYS, BORDER_KEYS};
#[cfg(test)]
pub(in crate::write) use color::THEME_COLOR_KEYS;
#[cfg(test)]
pub(in crate::write) use fill::FILL_KEYS;
#[cfg(test)]
pub(in crate::write) use font::FONT_KEYS;

// The tables of the names an enumerated key may take, for the tests that
// compare them with the JSON Schema of the ops.
#[cfg(test)]
pub(in crate::write) use alignment::{HORIZONTALS, VERTICALS};
#[cfg(test)]
pub(in crate::write) use border::STYLES as BORDER_STYLES;
#[cfg(test)]
pub(in crate::write) use fill::PATTERNS;
#[cfg(test)]
pub(in crate::write) use font::{ALIGNS as VERTICAL_ALIGNS, UNDERLINES};

/// The keys a `style` op takes.
pub(in crate::write) const STYLE_KEYS: &[&str] = &[
    "op",
    "name",
    "font",
    "fill",
    "border",
    "numberFormat",
    "alignment",
    "protection",
];

/// The keys the `protection` object of a `style` op takes.
pub(in crate::write) const STYLE_PROTECTION_KEYS: &[&str] = &["locked", "hidden"];

/// What a number format code that is refused says.
const FORMAT_RANGE: &str = "a format code of one or more characters XML 1.0 can hold";

/// A style declared under a name.
#[derive(Debug)]
pub(super) struct Declared {
    pub(super) name: String,
    pub(super) style: Style,
}

/// The style `raw` declares. `name` is needed, a string of one or more
/// characters.
pub(super) fn read(raw: &Raw) -> Result<Declared, OpFault> {
    let root = Object::root(&raw.value)?;
    root.only(STYLE_KEYS)?;
    let name = root.need("name", root.string("name")?)?;
    if name.is_empty() {
        return Err(out_of_range(
            &root,
            "name",
            "a name of one or more characters",
        ));
    }
    let style = Style {
        font: root.object("font")?.map(|o| font::read(&o)).transpose()?,
        fill: root.object("fill")?.map(|o| fill::read(&o)).transpose()?,
        border: root
            .object("border")?
            .map(|o| border::read(&o))
            .transpose()?,
        number_format: xml_text(&root, "numberFormat", FORMAT_RANGE)?,
        alignment: root
            .object("alignment")?
            .map(|o| alignment::read(&o))
            .transpose()?,
        protection: root
            .object("protection")?
            .map(|o| protection(&o))
            .transpose()?,
    };
    Ok(Declared {
        name: name.to_owned(),
        style,
    })
}

/// The protection `object` states.
fn protection(object: &Object<'_>) -> Result<Protection, OpFault> {
    object.only(STYLE_PROTECTION_KEYS)?;
    Ok(Protection {
        locked: object.boolean("locked")?,
        hidden: object.boolean("hidden")?,
    })
}

/// The string `key` of `object` holds, if it is there; `out_of_range` with
/// `hint` when it is empty or holds a character XML 1.0 cannot hold.
fn xml_text(object: &Object<'_>, key: &str, hint: &str) -> Result<Option<String>, OpFault> {
    match object.string(key)? {
        None => Ok(None),
        Some(text) if !text.is_empty() && text.chars().all(is_xml_char) => {
            Ok(Some(text.to_owned()))
        }
        Some(_) => Err(out_of_range(object, key, hint)),
    }
}

/// The `out_of_range` fault of `key` of `object`, whose range is `hint`.
fn out_of_range(object: &Object<'_>, key: &str, hint: &str) -> OpFault {
    OpFault::at(OpReason::OutOfRange, &object.child(key), hint)
}

#[cfg(test)]
mod tests;
