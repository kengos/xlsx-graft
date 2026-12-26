//! The XML of a `dataValidation` element: its attributes, and the element of
//! SpreadsheetML itself or of the x14 extension.

use super::{Alert, AlertStyle, ValidationRule};
use crate::sheet::follow::{Mark, close_mark, open_mark};
use crate::sheet::write_attributes;
use crate::xstring::{escaped, escaped_attribute};
use std::io::{self, Write};
use xlsx_graft_cell::xml_text;

/// The attributes of the element of `rule` other than `sqref`, in the order
/// of the schema, each only when it differs from the value of an absent
/// attribute. Titles and messages have their `_xHHHH_` escapes made.
/// `dropdown` says whether a list shows its arrow (`None` for no list), and
/// `extension` whether the element is in the x14 extension.
pub(super) fn attributes(
    rule: &ValidationRule,
    type_name: &str,
    operator: Option<&str>,
    dropdown: Option<bool>,
    extension: bool,
) -> Vec<(&'static str, String)> {
    let one = |written: bool| written.then(|| "1".to_owned());
    let text = |value: Option<&String>| value.map(|value| escaped_attribute(value));
    let alert = rule.alert.as_ref();
    let prompt = rule.prompt.as_ref();
    let style = alert.and_then(|alert: &Alert| match alert.style {
        AlertStyle::Stop => None,
        AlertStyle::Warning => Some("warning".to_owned()),
        AlertStyle::Information => Some("information".to_owned()),
    });
    let drop_down = dropdown.is_some_and(|shown| writes_show_drop_down(shown, extension));
    [
        ("type", Some(type_name.to_owned())),
        ("errorStyle", style),
        ("operator", operator.map(str::to_owned)),
        ("allowBlank", one(rule.allow_blank)),
        ("showDropDown", one(drop_down)),
        ("showInputMessage", one(prompt.is_some())),
        ("showErrorMessage", one(alert.is_some())),
        ("errorTitle", text(alert.and_then(|a| a.title.as_ref()))),
        ("error", text(alert.and_then(|a| a.message.as_ref()))),
        ("promptTitle", text(prompt.and_then(|p| p.title.as_ref()))),
        ("prompt", text(prompt.map(|p| &p.message))),
    ]
    .into_iter()
    .filter_map(|(name, value)| value.map(|value| (name, value)))
    .collect()
}

/// Whether `showDropDown="1"` is written for a list that shows its arrow when
/// `shown`. The two forms of the element mean the opposite by it: in
/// SpreadsheetML itself Excel reads `1` as "hide the arrow", while the table
/// of [MS-XLSX] §2.6.5 gives "true" as "show" for the x14 element.
fn writes_show_drop_down(shown: bool, extension: bool) -> bool {
    shown == extension
}

/// Writes `<dataValidation>` of SpreadsheetML itself, `prefix` before each
/// element name.
pub(super) fn write_plain(
    out: &mut dyn Write,
    prefix: &str,
    attributes: &[(&str, String)],
    sqref: String,
    formulas: &[String],
) -> io::Result<()> {
    write!(out, "<{prefix}dataValidation")?;
    write_attributes(out, attributes)?;
    write_attributes(out, &[("sqref", sqref)])?;
    out.write_all(b">")?;
    for (number, formula) in (1..).zip(formulas) {
        write!(out, "<{prefix}formula{number}>")?;
        write_text(out, formula)?;
        write!(out, "</{prefix}formula{number}>")?;
    }
    write!(out, "</{prefix}dataValidation>")
}

/// Writes `<x14:dataValidation>` with its `xm:f` formulas, between the marks
/// of `mark`, and `xm:sqref`.
pub(super) fn write_extension(
    out: &mut dyn Write,
    attributes: &[(&str, String)],
    sqref: &str,
    formulas: &[String],
    mark: Option<Mark>,
) -> io::Result<()> {
    out.write_all(b"<x14:dataValidation")?;
    write_attributes(out, attributes)?;
    out.write_all(b">")?;
    for (number, formula) in (1..).zip(formulas) {
        write!(out, "<x14:formula{number}><xm:f>")?;
        open_mark(out, mark)?;
        write_text(out, formula)?;
        close_mark(out, mark)?;
        write!(out, "</xm:f></x14:formula{number}>")?;
    }
    write!(out, "<xm:sqref>{sqref}</xm:sqref></x14:dataValidation>")
}

/// Writes `formula` as the text of an element: its `_xHHHH_` escapes made,
/// then XML's.
fn write_text(out: &mut dyn Write, formula: &str) -> io::Result<()> {
    xml_text(&escaped(formula), |piece| out.write_all(piece.as_bytes()))
}
