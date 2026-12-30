//! [`DataDocument`]: one of the two documents a template takes its data from,
//! and the messages, the rule and the fix of their codes (`definitions_*` and
//! `params_*`), which differ only in which document they name.

use crate::{DataLimit, DataReason, DecidedBy, Echo, Fix, Limit, OptionalNumber};
use std::fmt;

/// One of the two documents a template takes its data from. It displays as
/// the messages name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataDocument {
    /// definitions.yml, which says what the params hold.
    Definitions,
    /// params.json, the data itself.
    Params,
}

impl fmt::Display for DataDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Definitions => "definitions",
            Self::Params => "params",
        })
    }
}

impl DataDocument {
    /// The policy key that sets how large the document may be.
    pub(crate) fn size_key(self) -> &'static str {
        match self {
            Self::Definitions => "maxDefinitionsBytes",
            Self::Params => "maxParamsBytes",
        }
    }

    /// The message of a document that cannot be read for `reason`.
    pub(crate) fn invalid_message(
        self,
        key: &Echo,
        reason: DataReason,
        detail: &Echo,
        line: OptionalNumber,
        column: OptionalNumber,
    ) -> String {
        match reason {
            DataReason::NotUtf8 => format!("the {self} are not UTF-8"),
            DataReason::NotObject => format!("the {self} are not an object of keys and values"),
            DataReason::Malformed
            | DataReason::NonFinite
            | DataReason::NotAllowed
            | DataReason::OverLimit => {
                format!(
                    "the {self} cannot be read{}: {detail}",
                    place(key, line, column)
                )
            }
        }
    }

    /// The message of a document of `length` bytes, more than `limit`.
    pub(crate) fn too_large_message(self, length: u64, limit: Limit) -> String {
        format!("the {self} are {length} bytes; the limit is {limit}")
    }

    /// The message of a document over a limit other than its size.
    pub(crate) fn limit_message(
        self,
        key: &Echo,
        detail: &Echo,
        line: OptionalNumber,
        column: OptionalNumber,
    ) -> String {
        format!(
            "the {self} are over a limit{}: {detail}",
            place(key, line, column)
        )
    }

    /// The limit on the size of the document as what decided the problem.
    pub(crate) fn decided_by_size(self, limit: Limit) -> DecidedBy {
        DecidedBy::limit(self.size_key(), limit)
    }

    /// The policy line that admits a document of `length` bytes.
    pub(crate) fn fix_size(self, length: u64) -> Fix {
        Fix::policy(format!("{}: {length}", self.size_key()))
    }

    /// The limit that decides `exceeded` as what decided the problem.
    pub(crate) fn decided_by(self, exceeded: DataLimit, limit: Limit) -> DecidedBy {
        DecidedBy::limit(exceeded.policy_key(self), limit)
    }

    /// The policy line that raises the limit that decides `exceeded` to
    /// `needed`.
    pub(crate) fn fix(self, exceeded: DataLimit, needed: u64) -> Fix {
        Fix::policy(format!("{}: {needed}", exceeded.policy_key(self)))
    }
}

/// Where in the document the problem is, as a message says it: the line and
/// the column when they are known, else the key when there is one.
fn place(key: &Echo, line: OptionalNumber, column: OptionalNumber) -> String {
    match (line.0, column.0) {
        (Some(line), Some(column)) => format!(" (line {line}, column {column})"),
        _ if key.as_str().is_empty() => String::new(),
        _ => format!(" at `{key}`"),
    }
}

#[cfg(test)]
mod tests;
