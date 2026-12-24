//! [`ReferenceError`]: why a URI names no reference page or no skill file.

use thiserror::Error;

/// A URI that names no reference page or no skill file.
///
/// The error does not repeat the URI: the caller has it, and a URI from a
/// client is untrusted input of any length.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReferenceError {
    /// The URI does not start with [`URI_PREFIX`](crate::URI_PREFIX), or
    /// the page name after the prefix is not the name of an embedded page.
    #[error("no reference page has this URI; the page URIs are xlsx-graft://reference/<page>")]
    UnknownUri,
    /// The URI is not the URI of a skill's `SKILL.md`
    /// ([`skill`](crate::skill())) or of a skill's file
    /// ([`skill_file`](crate::skill_file)).
    #[error(
        "no skill file has this URI; a skill's files have the URIs skill://<skill>/<path>, such as skill://<skill>/SKILL.md"
    )]
    UnknownSkillUri,
}
