//! The skill the crate embeds: [`skills`] lists it with its front matter
//! and, for each of its files, the URI, `mimeType`, text, SHA-256 digest
//! and size; [`skill()`] looks a skill up by the URI of its `SKILL.md`, and
//! [`skill_file`] looks a file up by its URI. The list of files is built by
//! `skill/files.rs` and each digest by `skill/digest.rs`.

mod digest;
mod files;

#[cfg(test)]
pub(crate) use files::GUIDES;

use crate::ReferenceError;
use files::{FileSource, SkillSource};
use std::sync::OnceLock;

/// The part of every skill file's URI before the skill's name.
pub const SKILL_URI_PREFIX: &str = "skill://";

/// One skill, as [`skills`] and [`skill()`] return it.
#[derive(Debug, PartialEq, Eq)]
pub struct Skill {
    uri: String,
    frontmatter: Frontmatter,
    files: Vec<SkillFile>,
}

impl Skill {
    /// The [`Skill`] made from `source`, with the digest and size of each of
    /// its files.
    fn new(source: SkillSource) -> Self {
        Self {
            uri: source.uri,
            frontmatter: source.frontmatter,
            files: source
                .files
                .into_iter()
                .map(SkillFile::with_digest)
                .collect(),
        }
    }

    /// The URI of the skill's `SKILL.md`, `skill://<name>/SKILL.md`.
    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The front matter of the skill's `SKILL.md`.
    #[must_use]
    pub fn frontmatter(&self) -> &Frontmatter {
        &self.frontmatter
    }

    /// Every file of the skill: `SKILL.md` first, then the reference files.
    #[must_use]
    pub fn files(&self) -> &[SkillFile] {
        &self.files
    }
}

/// The front matter of a `SKILL.md`: the values of its two keys, `name` and
/// `description`.
#[derive(Debug, PartialEq, Eq)]
pub struct Frontmatter {
    name: &'static str,
    description: &'static str,
}

impl Frontmatter {
    /// The skill's name, which is also the last segment of the skill's path in
    /// its files' URIs (`skill://<name>/…`).
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// What the skill does and when to use it.
    #[must_use]
    pub fn description(&self) -> &'static str {
        self.description
    }
}

/// One file of a skill.
#[derive(Debug, PartialEq, Eq)]
pub struct SkillFile {
    uri: String,
    mime_type: &'static str,
    text: &'static str,
    digest: String,
    size: usize,
}

impl SkillFile {
    /// The [`SkillFile`] made from `source`, with the digest and size of
    /// `source.text`.
    fn with_digest(source: FileSource) -> Self {
        let digest = digest::of(source.text.as_bytes());
        Self {
            uri: source.uri,
            mime_type: source.mime_type,
            text: source.text,
            digest: digest.value,
            size: digest.size,
        }
    }

    /// The file's URI, `skill://<name>/<path in the skill>`.
    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The file's `mimeType`.
    #[must_use]
    pub fn mime_type(&self) -> &'static str {
        self.mime_type
    }

    /// The file's text.
    #[must_use]
    pub fn text(&self) -> &'static str {
        self.text
    }

    /// `sha256:` and the 64 lowercase hex digits of the SHA-256 of the bytes
    /// of [`SkillFile::text`].
    #[must_use]
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// The number of bytes of [`SkillFile::text`].
    #[must_use]
    pub fn size(&self) -> usize {
        self.size
    }
}

/// Every embedded skill, computed on the first call. Empty when the front
/// matter of the embedded `SKILL.md` is not of the form that `files::of` reads
/// or its `name` is not `xlsx-graft`; the tests check that the list holds the
/// `xlsx-graft` skill.
#[must_use]
pub fn skills() -> &'static [Skill] {
    static SKILLS: OnceLock<Vec<Skill>> = OnceLock::new();
    SKILLS.get_or_init(|| {
        files::of(files::SKILL_MD, files::GUIDES, crate::pages())
            .map(Skill::new)
            .into_iter()
            .collect()
    })
}

/// The skill whose `SKILL.md` has the URI `uri`.
///
/// # Errors
///
/// [`ReferenceError::UnknownSkillUri`] when no skill's `SKILL.md` has this
/// URI. `uri` is compared byte for byte: no case folding, no
/// percent-decoding, no path normalisation.
pub fn skill(uri: &str) -> Result<&'static Skill, ReferenceError> {
    skills()
        .iter()
        .find(|s| s.uri() == uri)
        .ok_or(ReferenceError::UnknownSkillUri)
}

/// The skill file whose URI is `uri`.
///
/// # Errors
///
/// [`ReferenceError::UnknownSkillUri`] when no file of any skill has this
/// URI. `uri` is compared byte for byte, as [`skill()`] compares it.
pub fn skill_file(uri: &str) -> Result<&'static SkillFile, ReferenceError> {
    skills()
        .iter()
        .flat_map(Skill::files)
        .find(|f| f.uri() == uri)
        .ok_or(ReferenceError::UnknownSkillUri)
}

#[cfg(test)]
mod tests;
