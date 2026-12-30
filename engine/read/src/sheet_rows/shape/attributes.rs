//! [`attributes`]: the attributes each element of a worksheet part may have,
//! read into what the walk needs of them ([`Values`]).

use super::Frame;
use crate::CellRef;
use crate::compat::Ignorable;
use crate::schema::{is_space, namespace, refuse};
use crate::shared_strings::rst;
use crate::sheet_rows::Halt;
use std::io::BufRead;
use xlsx_graft_diagnostics::{Diagnostic, Echo, SchemaReason};
use xlsx_graft_xml::events::BytesStart;
use xlsx_graft_xml::name::ResolveResult;
use xlsx_graft_xml::{XmlStreamReader, XmlVersion};

/// A cell's type, its `t` (ST_CellType, §18.18.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sheet_rows) enum Kind {
    /// `n`, the default: a number.
    Number,
    /// `s`: the index of a shared string.
    Shared,
    /// `str`: a formula's string.
    Formula,
    /// `inlineStr`: the string of its `is`.
    Inline,
    /// `b`: a boolean.
    Bool,
    /// `e`: an error value.
    Error,
    /// `d`: an ISO 8601 date-time.
    Date,
}

/// What the attributes of an element read give.
#[derive(Debug)]
pub(in crate::sheet_rows) struct Values {
    /// `r` of a `row`: its number.
    pub(in crate::sheet_rows) row: Option<u32>,
    /// `r` of a `c`: where it stands.
    pub(in crate::sheet_rows) cell: Option<CellRef>,
    /// `t` of a `c`.
    pub(in crate::sheet_rows) kind: Kind,
    /// `s` of a `c`, when it is an `unsignedInt`; `Some(None)` when it is
    /// not, which matters only to a number.
    pub(in crate::sheet_rows) style: Option<Option<u32>>,
}

/// Reads the attributes of `start`, an element read as `frame` at
/// `offset`, entered in `ignorable`: names in it what its `mc:Ignorable`
/// names, passes over those in them, and refuses one the schema does not
/// give it or a value it reads that is not one of its type. A row's number
/// outside the sheet, or a cell's `r` that names no cell of it, is
/// `cell_reference_invalid`.
pub(in crate::sheet_rows) fn attributes<B: BufRead>(
    frame: &Frame,
    start: &BytesStart<'_>,
    reader: &XmlStreamReader<B>,
    ignorable: &mut Ignorable,
    offset: u64,
) -> Result<Values, Halt> {
    let allowed: &[&str] = match frame {
        Frame::Row { .. } => &[
            "r",
            "spans",
            "s",
            "customFormat",
            "ht",
            "hidden",
            "customHeight",
            "outlineLevel",
            "collapsed",
            "thickTop",
            "thickBot",
            "ph",
        ],
        Frame::Cell { .. } => &["r", "s", "t", "cm", "vm", "ph"],
        Frame::Rst(frame) => rst::allowed(frame),
        // ECMA-376-1:2016 `sml.xsd` declares no `xml:space` on the root
        // `worksheet`, but caxlsx 4.5.0 writes one there by default. XML 1.0
        // (Fifth Edition) §2.10 defines `xml:space` for any element (a valid
        // document declares it where it is used), and the text of a `t`
        // keeps its white space whatever `xml:space` says, so the root's is
        // taken and not read.
        Frame::Worksheet { .. } => &["xml:space"],
        Frame::SheetData | Frame::Value => &[],
    };
    ignorable.take(start, reader, offset)?;
    let mut values = Values {
        row: None,
        cell: None,
        kind: Kind::Number,
        style: None,
    };
    // Namespace declarations are not attributes.
    let attributes = (start.attributes().flatten()).filter(|attribute| {
        let key = attribute.key.as_ref();
        key != "xmlns" && !key.starts_with("xmlns:")
    });
    for attribute in attributes {
        let name = attribute.key.as_ref();
        let (resolved, local) = reader.resolve_attribute(attribute.key);
        // `xml:space` is bound to XML's own namespace, which needs no
        // declaration.
        let unbound = matches!(resolved, ResolveResult::Unbound) || name.starts_with("xml:");
        if !(unbound && allowed.contains(&name)) {
            if ignorable.passes_over(namespace(&resolved), local.as_ref()) {
                continue;
            }
            return Err(refuse(offset, SchemaReason::UnexpectedAttribute, name).into());
        }
        let read = || attribute.normalized_value(XmlVersion::Implicit1_0);
        let invalid = || Halt::from(refuse(offset, SchemaReason::InvalidValue, name));
        match (frame, name) {
            (Frame::Row { .. }, "r") => {
                let value = read().unwrap_or_default();
                let number = value.trim_matches(is_space).parse::<u32>();
                let number = number.map_err(|_| invalid())?;
                if number == 0 || number > CellRef::MAX_ROW {
                    return Err(reference(&value));
                }
                values.row = Some(number);
            }
            (Frame::Cell { .. }, "r") => {
                let value = read().unwrap_or_default();
                values.cell = Some(CellRef::parse(&value).map_err(|_| reference(&value))?);
            }
            (Frame::Cell { .. }, "t") => {
                values.kind = match read().unwrap_or_default().as_ref() {
                    "n" => Kind::Number,
                    "s" => Kind::Shared,
                    "str" => Kind::Formula,
                    "inlineStr" => Kind::Inline,
                    "b" => Kind::Bool,
                    "e" => Kind::Error,
                    "d" => Kind::Date,
                    _ => return Err(invalid()),
                };
            }
            (Frame::Cell { .. }, "s") => {
                let value = read().unwrap_or_default();
                values.style = Some(value.trim_matches(is_space).parse::<u32>().ok());
            }
            _ => {}
        }
    }
    Ok(values)
}

/// `cell_reference_invalid` for `reference`.
pub(in crate::sheet_rows) fn reference(reference: &str) -> Halt {
    Halt::from(Diagnostic::CellReferenceInvalid {
        reference: Echo::new(reference),
    })
}
