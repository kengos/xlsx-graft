//! [`EncodedCell`]: a cell's value checked and held as the `t` and the body
//! of its `<c>` element, so that the check and the writing can be done apart,
//! and the element written with a prefix.

use super::Written;
use super::formula;
use super::number::{integer, number};
use super::text::{truncate, write_t_in};
use crate::{CellError, CellRef, CellValue, DateSystem};
use std::io::{self, Write};
use std::num::NonZeroU32;

/// What goes between the start tag of a `<c>` and its end.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Body {
    /// Nothing: the element is empty.
    Nothing,
    /// A `<v>` holding the text.
    Value(String),
    /// An `<is>` holding the text as a `<t>`.
    Inline(String),
    /// An `<f>` holding the text (already escaped as XML) and, when the
    /// formula is an array formula, `t="array"` and the `ref`; then a `<v>`
    /// if the formula has a value.
    Formula {
        array: Option<String>,
        text: String,
        value: Option<String>,
    },
}

/// A value checked, and held as the `t` and the body of a `<c>` element
/// (ECMA-376-1:2016 §18.3.1.4), whose text it owns: it does not borrow from
/// the [`CellValue`] it was made of, so it can be kept until the element is
/// written.
///
/// [`write_cell`](crate::write_cell) is [`new`](Self::new) and then
/// [`write`](Self::write) with no prefix. A caller that writes into a
/// part whose root has a prefix and no default namespace
/// (`<x:worksheet>`) writes the element with that prefix.
///
/// A [`CellValue::Formula`] is held as its `t`, its `cm`, its `<f>` and its
/// `<v>`; the range of an array formula is checked against the cell `at`
/// given to [`new`](Self::new), so write the element at that cell.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodedCell {
    t: Option<&'static str>,
    cm: Option<NonZeroU32>,
    body: Body,
}

impl EncodedCell {
    /// Checks `value`, to be written as the cell `at`, and holds it as the
    /// `t`, the `cm` and the body of its `<c>` element, with the rules
    /// [`write_cell`](crate::write_cell) says (the `t` written, the strings
    /// that are inline strings, the cut of a string of more than 32,767
    /// UTF-16 code units). `system` is the date system the workbook counts a
    /// date, time or elapsed time in. The [`Written`] says whether a string
    /// was cut.
    ///
    /// # Errors
    ///
    /// [`CellError::NotFinite`], [`CellError::InexactInteger`],
    /// [`CellError::DateOutOfRange`] and [`CellError::ArrayRange`], as
    /// [`write_cell`](crate::write_cell) says. It never returns
    /// [`CellError::Io`]: nothing is written.
    pub fn new(
        value: &CellValue<'_>,
        at: CellRef,
        system: DateSystem,
    ) -> Result<(Self, Written), CellError> {
        let (t, body, written) = match *value {
            CellValue::Empty => (None, Body::Nothing, Written::Whole),
            CellValue::String(text) => {
                let (text, written) = truncate(text);
                (Some("inlineStr"), Body::Inline(text.to_owned()), written)
            }
            CellValue::Number(x) => numeric(number(x)?),
            CellValue::Integer(n) => numeric(integer(n)?),
            CellValue::Bool(b) => fixed("b", if b { "1" } else { "0" }),
            CellValue::Error(e) => fixed("e", e.text()),
            CellValue::Date(d) => {
                numeric(number(d.serial(system).ok_or(CellError::DateOutOfRange)?)?)
            }
            CellValue::Time(t) => numeric(number(t.serial())?),
            CellValue::DateTime(d) => {
                numeric(number(d.serial(system).ok_or(CellError::DateOutOfRange)?)?)
            }
            CellValue::Elapsed(e) => {
                numeric(number(e.serial(system).ok_or(CellError::DateOutOfRange)?)?)
            }
            CellValue::SharedString(i) => (Some("s"), Body::Value(i.to_string()), Written::Whole),
            CellValue::Formula { text, kind, result } => formula::body(text, kind, result, at)?,
        };
        let cm = match *value {
            CellValue::Formula { kind, .. } => formula::metadata(kind),
            _ => None,
        };
        Ok((Self { t, cm, body }, written))
    }

    /// Writes the element as the cell `at`, with the cell format `style` (the
    /// index into `cellXfs`; none and 0, the default, write no `s`).
    ///
    /// `prefix` is the root's prefix and `:` (`"x:"`), or `""` when the root
    /// has none; it goes before the name of each element written: `c`, `v`,
    /// `is`, `t` and `f`. `at` is the cell given to [`new`](Self::new).
    ///
    /// # Errors
    ///
    /// The error of writing to `out`.
    pub fn write(
        &self,
        out: &mut impl Write,
        at: CellRef,
        style: Option<u32>,
        prefix: &str,
    ) -> io::Result<()> {
        write!(out, r#"<{prefix}c r="{at}""#)?;
        if let Some(style) = style.filter(|&style| style != 0) {
            write!(out, r#" s="{style}""#)?;
        }
        if let Some(t) = self.t {
            write!(out, r#" t="{t}""#)?;
        }
        if let Some(cm) = self.cm {
            write!(out, r#" cm="{cm}""#)?;
        }
        match &self.body {
            Body::Nothing => out.write_all(b"/>"),
            Body::Value(v) => write!(out, "><{prefix}v>{v}</{prefix}v></{prefix}c>"),
            Body::Formula { array, text, value } => {
                write!(out, "><{prefix}f")?;
                if let Some(array) = array {
                    write!(out, r#" t="array" ref="{array}""#)?;
                }
                write!(out, ">{text}</{prefix}f>")?;
                if let Some(value) = value {
                    write!(out, "<{prefix}v>{value}</{prefix}v>")?;
                }
                write!(out, "</{prefix}c>")
            }
            Body::Inline(text) => {
                write!(out, "><{prefix}is>")?;
                write_t_in(out, prefix, text)?;
                write!(out, "</{prefix}is></{prefix}c>")
            }
        }
    }
}

/// A number's `<v>`, with no `t`.
fn numeric(text: String) -> (Option<&'static str>, Body, Written) {
    (None, Body::Value(text), Written::Whole)
}

/// A `<v>` of a fixed text, with the `t` `t`.
fn fixed(t: &'static str, text: &str) -> (Option<&'static str>, Body, Written) {
    (Some(t), Body::Value(text.to_owned()), Written::Whole)
}

#[cfg(test)]
mod tests;
