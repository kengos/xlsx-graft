//! Tests that the reasons the pages name are the reasons the engine has: the
//! `reason` column of the two tables of `diagnostics-write` (`op_invalid` and
//! `op_refused`) lists the reasons of `OpReason` and of `OpRefusal`, and each
//! reason that a section of `write-ops-cell-rules` lists under `Faults` or
//! `Refusals` is a reason of the matching table.
//!
//! These tests do not compare:
//! - the `hint` and `pointer` columns of the tables of `diagnostics-write`;
//! - whether the `Faults` line of an op lists every reason the op gives;
//! - the names of the reasons written inside parentheses or in the paragraphs
//!   of `write-ops-cell-rules` (a misspelled name there still passes);
//! - the sentences of the paragraphs of either page.
//!
//! A reviewer compares these four against the implementation.

use super::diagnostics::{Section, sections};
use std::collections::BTreeSet;
use xlsx_graft_diagnostics::{OpReason, OpRefusal};

/// The section `## <code>` of `diagnostics-write`.
fn code_section(code: &str) -> Section {
    sections(|name| name == "diagnostics-write")
        .into_iter()
        .find(|section| section.heading == code)
        .unwrap_or_else(|| panic!("diagnostics-write has no \"## {code}\" section"))
}

/// The reasons in the first column of the table of `section`: the rows after
/// the line of dashes that follows the header row, each cell with its
/// backticks removed.
fn table_reasons(section: &Section) -> Vec<String> {
    let rows = section
        .lines
        .iter()
        .skip_while(|line| !line.starts_with("| ---"))
        .skip(1)
        .take_while(|line| line.starts_with('|'));
    rows.filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split_once('`'))
        .map(|(reason, _)| reason.to_string())
        .collect()
}

/// The words of `line` in backticks that are outside parentheses: in a
/// `Faults` or `Refusals` line, the reasons (an explanation of a reason is in
/// parentheses, and so are the keys and the pointers it names).
fn listed(line: &str) -> Vec<String> {
    let (mut depth, mut open, mut word) = (0_usize, false, String::new());
    let mut found = Vec::new();
    for c in line.chars() {
        match c {
            '`' if open => {
                open = false;
                let closed = std::mem::take(&mut word);
                if depth == 0 {
                    found.push(closed);
                }
            }
            '`' => open = true,
            _ if open => word.push(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    found
}

/// Whether `listed` is one of `table`, or, when it ends with `_*`, the prefix
/// of one of them.
fn in_table(listed: &str, table: &BTreeSet<String>) -> bool {
    match listed.strip_suffix('*') {
        Some(prefix) => table.iter().any(|reason| reason.starts_with(prefix)),
        None => table.contains(listed),
    }
}

#[test]
fn the_tables_of_diagnostics_write_list_the_reasons_of_the_engine() {
    let wanted: [(&str, BTreeSet<String>); 2] = [
        (
            "op_invalid",
            OpReason::ALL.iter().map(ToString::to_string).collect(),
        ),
        (
            "op_refused",
            OpRefusal::ALL.iter().map(ToString::to_string).collect(),
        ),
    ];
    for (code, expected) in wanted {
        let in_page = table_reasons(&code_section(code));
        assert_eq!(
            in_page.iter().cloned().collect::<BTreeSet<_>>(),
            expected,
            "the reason column of the table of {code} in pages/diagnostics-write.md, \
             against the reasons of the engine (engine/diagnostics/src/reason)"
        );
        assert_eq!(in_page.len(), expected.len(), "a reason twice in {code}");
    }
}

#[test]
fn the_reasons_a_cell_rules_section_lists_are_in_the_matching_table() {
    let invalid: BTreeSet<String> = table_reasons(&code_section("op_invalid"))
        .into_iter()
        .collect();
    let refused: BTreeSet<String> = table_reasons(&code_section("op_refused"))
        .into_iter()
        .collect();
    let mut checked = 0;
    for section in sections(|name| name == "write-ops-cell-rules") {
        for (prefix, table) in [("- Faults: ", &invalid), ("- Refusals: ", &refused)] {
            let lines: Vec<&str> = section
                .lines
                .iter()
                .copied()
                .filter(|line| line.starts_with(prefix))
                .collect();
            assert_eq!(
                lines.len(),
                1,
                "the section \"## {}\" needs exactly one line that starts with \"{prefix}\"",
                section.heading
            );
            let reasons = listed(lines[0]);
            assert!(!reasons.is_empty(), "\"{prefix}\" of {}", section.heading);
            for reason in reasons {
                assert!(
                    in_table(&reason, table),
                    "the section \"## {}\" lists `{reason}` after \"{prefix}\", which the matching \
                     table of pages/diagnostics-write.md has no row for",
                    section.heading
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no reason was read from write-ops-cell-rules");
}

#[test]
fn the_listed_reasons_are_the_backticked_words_outside_parentheses() {
    assert_eq!(
        listed("- Faults: `a`, `b_*` (the `x` of `/y`), `c` and `d` (see `e`)."),
        ["a", "b_*", "c", "d"]
    );
}
