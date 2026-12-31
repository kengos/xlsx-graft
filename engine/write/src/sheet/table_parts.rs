//! The `tableParts` element of a sheet (ECMA-376-1:2016 §18.3.1.95): a
//! `tablePart` (§18.3.1.94) for each table of the sheet, with the `Id` of the
//! relationship from the worksheet part to the table part.

use super::write_attributes;
use std::io::{self, Write};

/// How the attribute that holds the `Id` of a relationship is written:
/// `r:id`, with a prefix that stands for the namespace of relationships.
#[derive(Debug, Clone)]
pub(super) struct IdAttribute {
    /// The prefix, with no `:`.
    pub(super) prefix: String,
    /// The namespace of relationships, when the element that has the attribute
    /// must declare the prefix itself.
    pub(super) declares: Option<&'static str>,
}

impl IdAttribute {
    /// `r:id`, for a part whose root declares `r`.
    pub(super) fn declared() -> Self {
        Self {
            prefix: "r".to_owned(),
            declares: None,
        }
    }
}

/// Writes `<tableParts count="1"><tablePart r:id="rId1"/></tableParts>` for
/// the relationships `ids`. `prefix` goes before the element names.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_table_parts(
    out: &mut dyn Write,
    prefix: &str,
    attribute: &IdAttribute,
    ids: &[String],
) -> io::Result<()> {
    write!(out, "<{prefix}tableParts")?;
    write_attributes(out, &[("count", ids.len().to_string())])?;
    out.write_all(b">")?;
    write_each(out, prefix, attribute, ids)?;
    write!(out, "</{prefix}tableParts>")
}

/// Writes a `tablePart` for each of `ids`.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_each(
    out: &mut dyn Write,
    prefix: &str,
    attribute: &IdAttribute,
    ids: &[String],
) -> io::Result<()> {
    let declaration = format!("xmlns:{}", attribute.prefix);
    let key = format!("{}:id", attribute.prefix);
    for id in ids {
        write!(out, "<{prefix}tablePart")?;
        if let Some(namespace) = attribute.declares {
            write_attributes(out, &[(&declaration, namespace.to_owned())])?;
        }
        write_attributes(out, &[(&key, id.clone())])?;
        out.write_all(b"/>")?;
    }
    Ok(())
}
