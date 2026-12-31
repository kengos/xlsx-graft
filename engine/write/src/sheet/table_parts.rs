//! The `tableParts` element (ECMA-376-1:2016 §18.3.1.95) and its `tablePart`s,
//! each naming the relationship to a table part of the sheet.

use super::write_attributes;
use std::io::{self, Write};

/// How the attribute `r:id` is written: the prefix of the namespace of the
/// relationships, and the namespace to declare it with when the elements
/// around it do not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct IdPrefix {
    pub(super) prefix: String,
    pub(super) declare: Option<&'static str>,
}

impl IdPrefix {
    /// `r`, which the elements around declare.
    pub(super) fn declared() -> Self {
        Self {
            prefix: "r".to_owned(),
            declare: None,
        }
    }

    /// `r`, which each `tablePart` declares as `namespace`.
    pub(super) fn declaring(namespace: &'static str) -> Self {
        Self {
            declare: Some(namespace),
            ..Self::declared()
        }
    }
}

/// Writes a `tablePart` for each relationship `Id` of `ids`. `prefix` goes
/// before the element name.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_parts(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    ids: &[String],
) -> io::Result<()> {
    let name = &id.prefix;
    let declare = id
        .declare
        .map(|namespace| (format!("xmlns:{name}"), namespace));
    let key = format!("{name}:id");
    for value in ids {
        write!(out, "<{prefix}tablePart")?;
        if let Some((key, namespace)) = &declare {
            write_attributes(out, &[(key, (*namespace).to_owned())])?;
        }
        write_attributes(out, &[(&key, value.clone())])?;
        out.write_all(b"/>")?;
    }
    Ok(())
}

/// Writes a new `tableParts` of the relationship `Id`s `ids`, nothing for
/// none.
///
/// # Errors
///
/// The error of `out`.
pub(super) fn write_table_parts(
    out: &mut dyn Write,
    prefix: &str,
    id: &IdPrefix,
    ids: &[String],
) -> io::Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    write!(out, "<{prefix}tableParts count=\"{}\">", ids.len())?;
    write_parts(out, prefix, id, ids)?;
    write!(out, "</{prefix}tableParts>")
}
