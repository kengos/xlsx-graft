//! Tests of the public functions of the skill: [`skills`], [`skill()`] and
//! [`skill_file`], the limits of the embedded skill's files, and a check that
//! `skills/` holds only the embedded `SKILL.md`.

use super::*;
use crate::page;
use sha2::{Digest as _, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const SKILL_URI: &str = "skill://xlsx-graft/SKILL.md";

/// The text of `skills/xlsx-graft/SKILL.md`.
const SKILL_MD: &str = include_str!("../../skills/xlsx-graft/SKILL.md");

fn files() -> &'static [SkillFile] {
    skills().first().expect("one skill").files()
}

/// `sha256:<hex>` of `text`, computed by this function, not by `digest::of`.
fn sha256_of(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::from("sha256:"), |mut hex, byte| {
            write!(hex, "{byte:02x}").expect("writing to a String");
            hex
        })
}

#[test]
fn skills_lists_the_one_skill_with_its_front_matter_and_files() {
    let listed: Vec<_> = skills()
        .iter()
        .map(|s| {
            (
                s.uri(),
                s.frontmatter().name(),
                s.frontmatter().description(),
                s.files().iter().map(SkillFile::uri).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        vec![(
            SKILL_URI,
            "xlsx-graft",
            "Read, inspect and verify Excel workbooks (.xlsx, .xlsm) with the xlsx-graft MCP \
             server, and write them with the xlsx-graft command line. Use it when a task looks \
             inside a workbook, lists its sheets, defined names or cells, checks it for problems or for the \
             Excel versions it must open in, or adds or changes rows and cells. The MCP server \
             has no tool that writes; the skill says how to write with the CLI, or when to stop \
             and tell the user.",
            vec![
                SKILL_URI,
                "skill://xlsx-graft/references/guide-reading.md",
                "skill://xlsx-graft/references/guide-verifying.md",
                "skill://xlsx-graft/references/guide-writing.md",
            ],
        )]
    );
}

#[test]
fn the_skill_md_file_is_the_whole_embedded_file_as_markdown() {
    let first = files().first().expect("SKILL.md");
    assert_eq!(
        (first.mime_type(), first.text()),
        ("text/markdown", SKILL_MD)
    );
}

#[test]
fn the_digest_and_size_of_every_file_are_those_of_its_text_bytes() {
    let actual: Vec<_> = files()
        .iter()
        .map(|f| (f.uri(), f.digest().to_owned(), f.size()))
        .collect();
    let expected: Vec<_> = files()
        .iter()
        .map(|f| (f.uri(), sha256_of(f.text()), f.text().len()))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn every_reference_file_has_the_bytes_of_the_page_of_the_same_name() {
    for file in files().iter().skip(1) {
        let name = file
            .uri()
            .strip_prefix("skill://xlsx-graft/references/")
            .and_then(|rest| rest.strip_suffix(".md"))
            .expect("a file under references/");
        let page = page(&format!("xlsx-graft://reference/{name}")).expect("a page");
        assert_eq!(
            (file.mime_type(), file.text()),
            (page.mime_type(), page.body())
        );
    }
}

#[test]
fn the_embedded_skill_is_within_the_line_byte_file_count_and_front_matter_limits() {
    let front = skills().first().expect("one skill").frontmatter();
    let json = serde_json::json!({
        "name": front.name(),
        "description": front.description(),
    })
    .to_string();
    let total: usize = files().iter().map(SkillFile::size).sum();
    assert!(SKILL_MD.lines().count() <= 150, "lines of SKILL.md");
    assert!(SKILL_MD.len() < 1_000_000, "bytes of SKILL.md");
    assert!(json.len() < 32 * 1024, "bytes of the front matter as JSON");
    assert!(files().len() < 512, "number of files");
    assert!(total < 16 * 1024 * 1024, "bytes of all the files");
}

#[test]
fn skill_and_skill_file_find_each_listed_uri() {
    let first = skills().first().expect("one skill");
    assert_eq!(skill(SKILL_URI), Ok(first));
    for file in files() {
        assert_eq!(skill_file(file.uri()), Ok(file));
    }
}

#[test]
fn skill_and_skill_file_refuse_a_uri_that_is_not_listed() {
    for uri in [
        "",
        "xlsx-graft/SKILL.md",
        "skills://xlsx-graft/SKILL.md",
        "SKILL://xlsx-graft/SKILL.md",
        "skill://xlsx-graft/skill.md",
        "skill://xlsx-graft/SKILL.md/",
        "skill://xlsx-graft/",
        "skill://xlsx-graft",
        "skill://xlsx-graft/guide-reading.md",
        "skill://xlsx-graft/%53KILL.md",
        "xlsx-graft://reference/version",
    ] {
        assert_eq!(skill(uri), Err(ReferenceError::UnknownSkillUri), "{uri:?}");
        assert_eq!(
            skill_file(uri),
            Err(ReferenceError::UnknownSkillUri),
            "{uri:?}"
        );
    }
}

#[test]
fn the_error_for_an_unknown_skill_uri_does_not_repeat_the_uri() {
    let error = skill_file("skill://secret-name/SKILL.md").map(SkillFile::uri);
    assert_eq!(
        error.map_err(|e| e.to_string()),
        Err(
            "no skill file has this URI; a skill's files have the URIs skill://<skill>/<path>, \
             such as skill://<skill>/SKILL.md"
                .to_owned()
        )
    );
}

/// The path of every file under `dir`, relative to `root`, except
/// `.DS_Store`, the file the macOS Finder writes into a folder it shows.
fn files_under(root: &Path, dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a readable directory") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            found.extend(files_under(root, &path));
        } else if path.file_name().is_some_and(|n| n != ".DS_Store") {
            found.push(path.strip_prefix(root).expect("under root").to_owned());
        }
    }
    found
}

#[test]
fn the_skills_directory_holds_only_the_embedded_skill_md() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills");
    assert_eq!(
        files_under(&root, &root),
        vec![PathBuf::from("xlsx-graft/SKILL.md")]
    );
}
