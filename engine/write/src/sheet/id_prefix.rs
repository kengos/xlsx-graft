//! [`IdPrefix`]: how the elements that name a relationship of the sheet (a
//! `tablePart`, a `hyperlink`) write their `r:id`.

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

    /// `r`, which each element declares as `namespace`.
    pub(super) fn declaring(namespace: &'static str) -> Self {
        Self {
            declare: Some(namespace),
            ..Self::declared()
        }
    }

    /// Writes the attribute `r:id` with the value `id`, after the declaration
    /// of its prefix when the elements around do not have it.
    ///
    /// # Errors
    ///
    /// The error of `out`.
    pub(super) fn write(&self, out: &mut dyn Write, id: &str) -> io::Result<()> {
        let name = &self.prefix;
        if let Some(namespace) = self.declare {
            write_attributes(out, &[(&format!("xmlns:{name}"), namespace.to_owned())])?;
        }
        write_attributes(out, &[(&format!("{name}:id"), id.to_owned())])
    }
}
