//! What a document that cannot be read is reported as: the size, a problem of
//! the whole document, and docdefs' [`Error`], each as a [`Diagnostic`].

use super::limits::InForce;
use docdefs::{Error, Reason};
use xlsx_graft_diagnostics::{
    DataDocument, DataLimit, DataReason, Diagnostic, Echo, Limit, OptionalNumber,
};

/// The limits of docdefs that have a name in a diagnostic. The size of the
/// input has none: a document over it is a `*_too_large`.
const NAMES: &[(docdefs::Limit, DataLimit)] = &[
    (docdefs::Limit::Depth, DataLimit::Depth),
    (docdefs::Limit::Nodes, DataLimit::Nodes),
    (docdefs::Limit::AliasEvents, DataLimit::AliasEvents),
    (docdefs::Limit::TextBytes, DataLimit::TextBytes),
    (
        docdefs::Limit::AnchoredTextBytes,
        DataLimit::AnchoredTextBytes,
    ),
    (docdefs::Limit::AnchoredValues, DataLimit::AnchoredValues),
    (docdefs::Limit::SchemaDepth, DataLimit::SchemaDepth),
    (docdefs::Limit::SchemaNodes, DataLimit::SchemaNodes),
    (docdefs::Limit::EnumValues, DataLimit::EnumValues),
    (docdefs::Limit::DisplayFormats, DataLimit::DisplayFormats),
    (docdefs::Limit::KeyPath, DataLimit::KeyPath),
];

/// The name of `limit` in `names`, or `None` for one that a later docdefs
/// has and this crate does not know.
fn name_of(limit: docdefs::Limit, names: &[(docdefs::Limit, DataLimit)]) -> Option<DataLimit> {
    names
        .iter()
        .find(|(theirs, _)| *theirs == limit)
        .map(|(_, ours)| *ours)
}

/// `document` is `length` bytes, more than `limit`.
pub(super) fn too_large(document: DataDocument, length: u64, limit: Limit) -> Diagnostic {
    match document {
        DataDocument::Definitions => Diagnostic::DefinitionsTooLarge { length, limit },
        DataDocument::Params => Diagnostic::ParamsTooLarge { length, limit },
    }
}

/// `document` cannot be read as a whole, for a `reason` that says it all.
pub(super) fn of_whole(document: DataDocument, reason: DataReason) -> Diagnostic {
    invalid(document, reason, Place::default(), "")
}

/// `document` is refused by docdefs with `error`, read under `limits`.
pub(super) fn of_error(document: DataDocument, error: Error, limits: &InForce) -> Diagnostic {
    match error {
        Error::Syntax {
            line,
            column,
            message,
            ..
        } => {
            let place = Place::new(None, line, column);
            invalid(document, DataReason::Malformed, place, message.as_str())
        }
        Error::Located {
            path,
            line,
            column,
            reason,
            message,
            ..
        } => {
            // docdefs may add reasons: one that is not known here is
            // `not_allowed` too, and its words say what it is.
            let reason = if reason == Reason::NonFinite {
                DataReason::NonFinite
            } else {
                DataReason::NotAllowed
            };
            let place = Place::new(Some(path.as_str()), line, column);
            invalid(document, reason, place, message.as_str())
        }
        Error::OverLimit {
            limit,
            given,
            path,
            line,
            column,
            message,
            ..
        } => {
            let place = Place::new(path.as_ref().map(docdefs::Echo::as_str), line, column);
            let over = Over { limit, given };
            over_limit(document, over, place, message.as_str(), limits, NAMES)
        }
    }
}

/// The limit of docdefs that a document is over, and how much the document
/// has, when docdefs counted all of it.
struct Over {
    limit: docdefs::Limit,
    given: Option<usize>,
}

/// `document` is `over` a limit, which `names` gives the name of. A limit
/// that has no name there has no policy key to raise either, so the document
/// is one that cannot be read.
fn over_limit(
    document: DataDocument,
    over: Over,
    place: Place,
    detail: &str,
    limits: &InForce,
    names: &[(docdefs::Limit, DataLimit)],
) -> Diagnostic {
    let needed = |limit: Limit| {
        over.given
            .map_or(limit.value.saturating_add(1), |given| given as u64)
    };
    if over.limit == docdefs::Limit::InputBytes {
        let limit = limits.size(document);
        return too_large(document, needed(limit), limit);
    }
    let named = name_of(over.limit, names).zip(limits.deciding(document, over.limit));
    let Some((exceeded, limit)) = named else {
        return invalid(document, DataReason::OverLimit, place, detail);
    };
    let Place { key, line, column } = place;
    let (needed, detail) = (needed(limit), Echo::new(detail));
    match document {
        DataDocument::Definitions => Diagnostic::DefinitionsLimitExceeded {
            key,
            exceeded,
            detail,
            needed,
            limit,
            line,
            column,
        },
        DataDocument::Params => Diagnostic::ParamsLimitExceeded {
            key,
            exceeded,
            detail,
            needed,
            limit,
            line,
            column,
        },
    }
}

/// `document` cannot be read at `place`, for `reason`, in the words of
/// `detail`.
fn invalid(
    document: DataDocument,
    reason: DataReason,
    Place { key, line, column }: Place,
    detail: &str,
) -> Diagnostic {
    let detail = Echo::new(detail);
    match document {
        DataDocument::Definitions => Diagnostic::DefinitionsInvalid {
            key,
            reason,
            detail,
            line,
            column,
        },
        DataDocument::Params => Diagnostic::ParamsInvalid {
            key,
            reason,
            detail,
            line,
            column,
        },
    }
}

/// Where in a document a problem is.
struct Place {
    /// The path of the value, empty for the whole document.
    key: Echo,
    line: OptionalNumber,
    column: OptionalNumber,
}

impl Default for Place {
    /// The whole document.
    fn default() -> Self {
        Self::new(None, 0, 0)
    }
}

impl Place {
    /// The place docdefs gives: it writes the whole document as `.`, and a
    /// line and a column it does not know as 0.
    fn new(path: Option<&str>, line: usize, column: usize) -> Self {
        let known = |number: usize| OptionalNumber((line != 0).then_some(number as u64));
        Self {
            key: Echo::new(path.filter(|path| *path != ".").unwrap_or_default()),
            line: known(line),
            column: known(column),
        }
    }
}

#[cfg(test)]
mod tests;
