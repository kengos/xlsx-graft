//! Tests for the guide pages (`pages/guide-*.md`) and `SKILL.md`: every guide
//! is a file of the skill, `SKILL.md` names each one, the names the texts
//! write are names that exist, and the texts name no engine version.

use crate::embed;
use std::collections::BTreeSet;

/// The names of the guide pages.
const NAMES: [&str; 3] = ["guide-reading", "guide-verifying", "guide-writing"];

/// The words with a `-` that name the command line or a command of it, not a
/// page.
const CLI_NAMES: [&str; 3] = ["xlsx-graft", "describe-sheet", "describe-function"];

/// The text of `skills/xlsx-graft/SKILL.md`.
const SKILL_MD: &str = include_str!("../../skills/xlsx-graft/SKILL.md");

/// `SKILL.md` and the body of each guide page, each with its name.
fn texts() -> Vec<(&'static str, &'static str)> {
    let guides = crate::pages()
        .iter()
        .filter(|p| p.name().starts_with("guide-"))
        .map(|p| (p.name(), p.body()));
    std::iter::once(("SKILL.md", SKILL_MD))
        .chain(guides)
        .collect()
}

/// The words between a pair of backticks, on the lines of `text` that are not
/// in a code fence.
fn quoted_words(text: &str) -> Vec<&str> {
    let mut in_fence = false;
    let mut words = Vec::new();
    for line in text.lines() {
        if line.trim().starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence {
            words.extend(
                line.split('`')
                    .skip(1)
                    .step_by(2)
                    .flat_map(str::split_whitespace),
            );
        }
    }
    words
}

/// Whether `word` is two or more parts of `[a-z0-9]` joined by `separator`.
fn joined(word: &str, separator: char) -> bool {
    word.contains(separator)
        && word.split(separator).all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

#[test]
fn every_guide_has_its_page_and_is_a_file_of_the_skill() {
    for name in crate::skill::GUIDES {
        let uri = format!("{}{name}", crate::URI_PREFIX);
        assert!(crate::page(&uri).is_ok(), "GUIDES names {name}: no page");
    }
    let pages: Vec<&str> = crate::pages()
        .iter()
        .map(crate::Page::name)
        .filter(|name| name.starts_with("guide-"))
        .collect();
    assert_eq!(pages, NAMES, "the pages whose names start with guide-");
    assert_eq!(pages, crate::skill::GUIDES, "the guides the skill lists");
    let files: Vec<&str> = crate::skills()
        .iter()
        .flat_map(crate::Skill::files)
        .map(crate::SkillFile::uri)
        .collect();
    assert_eq!(
        files,
        [
            "skill://xlsx-graft/SKILL.md",
            "skill://xlsx-graft/references/guide-reading.md",
            "skill://xlsx-graft/references/guide-verifying.md",
            "skill://xlsx-graft/references/guide-writing.md",
        ]
    );
}

/// The words between a pair of backticks in `text`, in their order.
fn spans(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

#[test]
fn each_row_of_the_code_table_of_guide_verifying_has_the_codes_of_its_page_summary() {
    let guide = crate::page("xlsx-graft://reference/guide-verifying").expect("the guide");
    let mut rows = Vec::new();
    for line in guide.body().lines() {
        let mut cells = line.split('|').skip(1);
        let (Some(codes), Some(uri)) = (cells.next(), cells.next()) else {
            continue;
        };
        let [uri] = spans(uri)[..] else {
            continue;
        };
        let page = crate::page(uri).expect("the page of a row");
        assert_eq!(spans(codes), spans(page.summary()), "the row of {uri}");
        rows.push(uri.to_string());
    }
    let pages: Vec<String> = crate::pages()
        .iter()
        .filter(|p| p.name().starts_with("diagnostics-"))
        .map(crate::Page::uri)
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, pages, "one row for each diagnostics page");
}

#[test]
fn a_guide_page_documents_no_tool() {
    for name in NAMES {
        let uri = format!("{}{name}", crate::URI_PREFIX);
        let page = crate::page(&uri).expect("a guide page");
        assert!(page.tools().is_empty(), "{name} names tools");
    }
}

#[test]
fn skill_md_names_the_file_of_every_guide() {
    for name in NAMES {
        let file = format!("`references/{name}.md`");
        assert!(SKILL_MD.contains(&file), "SKILL.md does not name {file}");
    }
}

#[test]
fn every_page_uri_in_skill_md_and_the_guides_names_a_page() {
    let mut checked = 0;
    for (from, text) in texts() {
        for after in text.split(crate::URI_PREFIX).skip(1) {
            let name = after
                .split(|c: char| c.is_whitespace() || c == '`')
                .next()
                .unwrap_or_default()
                .trim_end_matches(['.', ',', ';', ')']);
            // `<page>` and `guide-<task>` stand for a name.
            if name.contains('<') {
                continue;
            }
            let uri = format!("{}{name}", crate::URI_PREFIX);
            assert!(crate::page(&uri).is_ok(), "{from}: no page has {uri}");
            checked += 1;
        }
    }
    assert!(checked > 0, "no page URI was read");
}

#[test]
fn every_quoted_name_with_a_hyphen_or_an_underscore_exists() {
    let pages: BTreeSet<&str> = crate::pages().iter().map(crate::Page::name).collect();
    let tools: BTreeSet<&str> = crate::pages()
        .iter()
        .flat_map(|p| p.tools().iter().copied())
        .collect();
    let diagnostics: BTreeSet<&str> = embed::PAGES
        .iter()
        .filter(|p| p.name.starts_with("diagnostics-"))
        .flat_map(|p| quoted_words(p.source))
        .collect();
    let mut checked = 0;
    for (from, text) in texts() {
        for word in quoted_words(text) {
            if joined(word, '-') {
                assert!(
                    pages.contains(word) || CLI_NAMES.contains(&word),
                    "{from}: `{word}` is no page and no name of the command line"
                );
                checked += 1;
            } else if joined(word, '_') {
                assert!(
                    tools.contains(word) || diagnostics.contains(word),
                    "{from}: `{word}` is no tool and no name a diagnostics page quotes"
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no quoted name was read");
}

#[test]
fn skill_md_and_the_guides_name_no_engine_version() {
    let version = env!("CARGO_PKG_VERSION");
    for (from, text) in texts() {
        assert!(
            !text.contains(version),
            "{from} names the version {version}"
        );
    }
}
