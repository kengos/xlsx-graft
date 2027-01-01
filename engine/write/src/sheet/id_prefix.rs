//! [`IdPrefix`]: how the elements that name a relationship of the sheet (a
//! `tablePart`, a `hyperlink`) write their `r:id`.

use super::write_attributes;
use std::io::{self, Write};

/// The prefix of the attribute `r:id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IdPrefix {
    /// The one that the elements around bind to the relationships.
    Bound(String),
    /// One that each element binds to this namespace, that of the
    /// relationships.
    Declared(&'static str),
}

impl IdPrefix {
    /// `r`, which the elements around bind.
    pub(super) fn r() -> Self {
        Self::Bound("r".to_owned())
    }

    /// Writes the attribute `r:id` with the value `id` of an element whose name
    /// starts with `element` (its prefix and `:`, or nothing), after the
    /// declaration of its prefix when the elements around do not have it. That
    /// prefix is never the one of the element, which would be of another
    /// namespace then.
    ///
    /// # Errors
    ///
    /// The error of `out`.
    pub(super) fn write(&self, out: &mut dyn Write, element: &str, id: &str) -> io::Result<()> {
        let prefix = match self {
            Self::Bound(prefix) => prefix,
            Self::Declared(namespace) => {
                let prefix = if element == "r:" { "rel" } else { "r" };
                let declaration = format!("xmlns:{prefix}");
                write_attributes(out, &[(&declaration, (*namespace).to_owned())])?;
                prefix
            }
        };
        write_attributes(out, &[(&format!("{prefix}:id"), id.to_owned())])
    }
}
