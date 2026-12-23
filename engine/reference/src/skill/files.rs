//! The files of the embedded skill and the front matter of its `SKILL.md`.

use super::{Frontmatter, SKILL_URI_PREFIX};
use crate::Page;

/// The name of the skill's directory in `skills/`, which the `name` of its
/// front matter must equal.
const SKILL_DIR: &str = "xlsx-graft";

/// The `mimeType` of `SKILL.md`.
const MARKDOWN: &str = "text/markdown";

/// The line that opens and closes the front matter.
const FENCE: &str = "---";

/// The characters that a description may hold besides ASCII letters and
/// digits.
const DESCRIPTION_PUNCTUATION: &str = " .,;-()/'";

/// The words that a YAML reader reads as a boolean or as null. They are
/// compared ignoring ASCII case.
const YAML_WORDS: [&str; 9] = ["true", "false", "yes", "no", "on", "off", "y", "n", "null"];

/// The text of `skills/xlsx-graft/SKILL.md`.
pub(super) const SKILL_MD: &str = include_str!("../../skills/xlsx-graft/SKILL.md");

/// The names of the pages that are the skill's `references/` files, in the
/// order the skill lists them.
pub(super) const GUIDES: &[&str] = &["guide-reading", "guide-verifying", "guide-writing"];

/// One file of the skill before its digest is computed.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FileSource {
    pub(super) uri: String,
    pub(super) mime_type: &'static str,
    pub(super) text: &'static str,
}

/// The skill before the digests of its files are computed.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct SkillSource {
    /// The URI of the skill's `SKILL.md`.
    pub(super) uri: String,
    pub(super) frontmatter: Frontmatter,
    pub(super) files: Vec<FileSource>,
}

/// The URI and front matter of the skill whose `SKILL.md` is `skill_md`, and
/// the files of the skill: `skill_md` as `SKILL.md`, then the body of each
/// page of `pages` that `guides` names, in the order of `guides`, under
/// `references/`. A name in `guides` that no page has is left out. `None`
/// when the front matter of `skill_md` is not of the form that
/// [`frontmatter`] accepts or its `name` is not the name of the skill's
/// directory.
pub(super) fn of(
    skill_md: &'static str,
    guides: &[&str],
    pages: &'static [Page],
) -> Option<SkillSource> {
    let frontmatter = frontmatter(skill_md).filter(|f| f.name == SKILL_DIR)?;
    let root = format!("{SKILL_URI_PREFIX}{SKILL_DIR}");
    let uri = format!("{root}/SKILL.md");
    let skill_file = FileSource {
        uri: uri.clone(),
        mime_type: MARKDOWN,
        text: skill_md,
    };
    let references = guides.iter().filter_map(|guide| {
        let page = pages.iter().find(|p| p.name() == *guide)?;
        Some(FileSource {
            uri: format!("{root}/references/{guide}.md"),
            mime_type: page.mime_type(),
            text: page.body(),
        })
    });
    let files = std::iter::once(skill_file).chain(references).collect();
    Some(SkillSource {
        uri,
        frontmatter,
        files,
    })
}

/// The front matter of `source`, a `SKILL.md`: a `---` line, the two lines
/// `name: <value>` and `description: <value>` in either order, and a `---`
/// line. Everything after the first `: ` is the value. `None` for any other
/// form, or a value that [`is_name`] or [`is_description`] refuses.
///
/// The front matter is not parsed as YAML. A value holds only the characters
/// that [`is_name`] or [`is_description`] lists, starts with a letter, does
/// not end with a space and is not one of [`YAML_WORDS`], because every YAML
/// 1.1 and 1.2 reader reads such a value, written without quotes, as a string
/// equal to the text after `: `.
fn frontmatter(source: &'static str) -> Option<Frontmatter> {
    let mut lines = source.lines();
    if lines.next()? != FENCE {
        return None;
    }
    let mut name = None;
    let mut description = None;
    loop {
        let line = lines.next()?;
        if line == FENCE {
            break;
        }
        let (key, value) = line.split_once(": ")?;
        let slot = match key {
            "name" => &mut name,
            "description" => &mut description,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    Some(Frontmatter {
        name: name.filter(|v| is_name(v))?,
        description: description.filter(|v| is_description(v))?,
    })
}

/// Whether `s` is a skill name: 1 to 64 of `[a-z0-9-]` that start with a
/// letter, no hyphen at the end and no two hyphens in a row, not the reserved
/// name `anthropic-skills`, and not one of [`YAML_WORDS`].
fn is_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s != "anthropic-skills"
        && !is_yaml_word(s)
}

/// Whether `s` is a description: 1 to 1,024 ASCII letters, digits and
/// [`DESCRIPTION_PUNCTUATION`] that start with a letter and do not end with a
/// space, and not one of [`YAML_WORDS`].
fn is_description(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.len() <= 1024
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || DESCRIPTION_PUNCTUATION.contains(c))
        && !s.ends_with(' ')
        && !is_yaml_word(s)
}

/// Whether `s` is one of [`YAML_WORDS`].
fn is_yaml_word(s: &str) -> bool {
    YAML_WORDS.iter().any(|word| s.eq_ignore_ascii_case(word))
}

#[cfg(test)]
mod tests;
