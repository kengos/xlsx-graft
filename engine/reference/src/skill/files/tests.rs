//! Tests of the files of the skill ([`of`]) with test pages, and of the
//! front matter a `SKILL.md` must have ([`frontmatter`]).

use super::*;
use crate::page;

const SKILL: &str = "---\nname: xlsx-graft\ndescription: Does things.\n---\n\nBody.\n";

/// A test page `name` whose body is `body`.
fn guide(name: &'static str, body: &str) -> Page {
    let source = format!("---\ntitle: t\nsummary: s\ntools: []\n---\n\n{body}");
    page::parse(name, source.leak()).expect("a test page")
}

fn source(uri: &str, text: &'static str) -> FileSource {
    FileSource {
        uri: uri.to_owned(),
        mime_type: "text/markdown",
        text,
    }
}

/// A `SKILL.md` whose front matter has the values `name` and `description`.
fn skill_md(name: &str, description: &str) -> &'static str {
    format!("---\nname: {name}\ndescription: {description}\n---\n").leak()
}

fn expected(name: &'static str, description: &'static str) -> Option<Frontmatter> {
    Some(Frontmatter { name, description })
}

#[test]
fn of_lists_skill_md_and_then_the_guides_in_the_order_of_the_names() {
    let pages = vec![
        guide("guide-writing", "# w\n"),
        guide("guide-reading", "# r\n"),
        guide("other", "# o\n"),
        guide("guide-verifying", "# v\n"),
    ]
    .leak();
    assert_eq!(
        of(SKILL, GUIDES, pages),
        Some(SkillSource {
            uri: "skill://xlsx-graft/SKILL.md".to_owned(),
            frontmatter: Frontmatter {
                name: "xlsx-graft",
                description: "Does things.",
            },
            files: vec![
                source("skill://xlsx-graft/SKILL.md", SKILL),
                source("skill://xlsx-graft/references/guide-reading.md", "# r\n"),
                source("skill://xlsx-graft/references/guide-verifying.md", "# v\n"),
                source("skill://xlsx-graft/references/guide-writing.md", "# w\n"),
            ],
        })
    );
}

#[test]
fn of_leaves_out_a_guide_that_has_no_page() {
    let pages = vec![guide("guide-writing", "# w\n")].leak();
    let files = of(SKILL, GUIDES, pages).map(|skill| skill.files);
    assert_eq!(
        files,
        Some(vec![
            source("skill://xlsx-graft/SKILL.md", SKILL),
            source("skill://xlsx-graft/references/guide-writing.md", "# w\n"),
        ])
    );
}

#[test]
fn of_is_none_when_the_name_is_not_the_name_of_the_skill_directory() {
    assert_eq!(of(skill_md("other", "d"), GUIDES, &[]), None);
}

#[test]
fn of_is_none_when_skill_md_does_not_start_with_a_front_matter_line() {
    assert_eq!(of("# no front matter\n", GUIDES, &[]), None);
}

#[test]
fn the_two_keys_are_read_in_either_order_from_lines_that_end_in_crlf() {
    assert_eq!(
        frontmatter("---\r\ndescription: D, e;f.\r\nname: a-1\r\n---\r\n"),
        expected("a-1", "D, e;f.")
    );
}

#[test]
fn a_front_matter_that_is_not_one_name_line_and_one_description_line_between_fences_is_none() {
    for source in [
        "",
        "name: a\ndescription: d\n---\n",
        "\n---\nname: a\ndescription: d\n---\n",
        "---\nname: a\ndescription: d\n",
        "---\n---\n",
        "---\nname: a\n---\n",
        "---\ndescription: d\n---\n",
        "---\nname: a\nname: a\ndescription: d\n---\n",
        "---\nname: a\ndescription: d\ndescription: d\n---\n",
        "---\nname: a\ndescription: d\nlicense: MIT\n---\n",
        "---\nname: a\ndescription: d\nno colon\n---\n",
        "---\nname: a\n\ndescription: d\n---\n",
        "---\nName: a\ndescription: d\n---\n",
        "---\nname:\ndescription: d\n---\n",
        "---\nname: a\ndescription:  \n---\n",
        "x\nname: a\ndescription: d\n---\n",
        "---\nname: \ndescription: d\n---\n",
    ] {
        assert_eq!(frontmatter(source), None, "{source:?}");
    }
}

#[test]
fn a_name_of_1_to_64_lowercase_letters_digits_and_single_inner_hyphens_is_read() {
    let longest: &'static str = "a".repeat(64).leak();
    for name in ["a", "b0", "a-b-9", longest] {
        assert_eq!(
            frontmatter(skill_md(name, "d")),
            expected(name, "d"),
            "{name:?}"
        );
    }
}

#[test]
fn a_name_that_breaks_a_rule_of_names_is_none() {
    let too_long = "a".repeat(65);
    for name in [
        too_long.as_str(),
        "A",
        "a_b",
        "a b",
        "a.b",
        "é",
        "-a",
        "a-",
        "a--b",
        "anthropic-skills",
    ] {
        assert_eq!(frontmatter(skill_md(name, "d")), None, "{name:?}");
    }
}

#[test]
fn a_description_of_1024_characters_is_read_and_one_of_1025_is_not() {
    let longest: &'static str = "a".repeat(1024).leak();
    let too_long = "a".repeat(1025);
    assert_eq!(frontmatter(skill_md("a", longest)), expected("a", longest));
    assert_eq!(frontmatter(skill_md("a", &too_long)), None);
}

#[test]
fn a_key_that_has_no_space_after_its_colon_is_none() {
    for source in [
        "---\nname:a\ndescription: d\n---\n",
        "---\nname: a\ndescription:d\n---\n",
    ] {
        assert_eq!(frontmatter(source), None, "{source:?}");
    }
}

#[test]
fn a_name_or_description_that_yaml_reads_as_a_boolean_or_null_is_none() {
    for word in [
        "true", "False", "YES", "no", "On", "off", "y", "N", "null", "NULL",
    ] {
        assert_eq!(frontmatter(skill_md("a", word)), None, "{word:?}");
    }
    for name in ["true", "false", "yes", "no", "on", "off", "y", "n", "null"] {
        assert_eq!(frontmatter(skill_md(name, "d")), None, "{name:?}");
    }
}

#[test]
fn a_name_that_starts_with_a_digit_is_none() {
    for name in ["0", "9-lives"] {
        assert_eq!(frontmatter(skill_md(name, "d")), None, "{name:?}");
    }
}

#[test]
fn a_description_of_the_characters_of_the_table_is_read() {
    let description = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 .,;-()/'";
    assert_eq!(
        frontmatter(skill_md("a", description)),
        expected("a", description)
    );
}

#[test]
fn a_description_that_holds_a_character_outside_the_table_is_none() {
    for character in [
        '@', '[', '`', '{', ':', '#', '"', '_', '=', '<', '\t', 'é', '\u{a0}',
    ] {
        let description = format!("a{character}b");
        assert_eq!(
            frontmatter(skill_md("a", &description)),
            None,
            "{description:?}"
        );
    }
}

#[test]
fn a_description_that_does_not_start_with_a_letter_or_ends_with_a_space_is_none() {
    for description in ["1 workbook", ".5", "(d", " d", "d "] {
        assert_eq!(
            frontmatter(skill_md("a", description)),
            None,
            "{description:?}"
        );
    }
}
