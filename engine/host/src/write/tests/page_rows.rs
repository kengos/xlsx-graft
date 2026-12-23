//! Compares each `op_invalid` and `op_refused` diagnostic that a test of the
//! rules observes with the pages `diagnostics-write` and
//! `write-ops-cell-rules`. The table of its code in `diagnostics-write` must
//! have a row for its reason, whose cells allow the observed values:
//! - pointer absent: the pointer cell has the word `none`;
//! - pointer `""`: the pointer cell is not only `none`;
//! - any other pointer: the pointer cell is neither only `none` nor only
//!   `empty`;
//! - hint empty: the hint cell has the word `empty`;
//! - hint not empty: the hint cell is not only `empty`.
//!
//! For an op that has a section in `write-ops-cell-rules`, the `Faults` or
//! `Refusals` line of that section must also list the reason (a name that
//! ends with `_*` lists each reason that starts with the name without its
//! `*`).
//!
//! These checks do not compare:
//! - the hint and the pointer themselves, and the explanation or the
//!   "such as" text of a cell (the tests of the ops compare them with
//!   literals);
//! - other args, such as `max`;
//! - which case applies when a cell has more than one (such as `/op when
//!   there is an op, else none`);
//! - the sentences of the paragraphs of either page, and
//!   the names in backticks inside the parentheses of a `Faults` or
//!   `Refusals` line;
//! - whether the `Faults` and `Refusals` lines list every reason an op gives
//!   (a reason that is only named there is compared once a test observes it);
//! - the tables after the first one of a section;
//! - the diagnostics whose code is not `op_invalid` or `op_refused`;
//! - the diagnostics that the `found()` of the other test files receive
//!   (`existing_cells.rs`, `layout.rs`, `values.rs`, `sheets.rs`,
//!   `formulas.rs`, `rows.rs` and `styles.rs` under `write/tests`): only the
//!   `found()` of `tests/rules.rs` and the `refusal()` of `totals/tests.rs`
//!   call this comparison;
//! - the `refusal()` and `refused()` helpers of the other tests.

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use xlsx_graft_reference::page;

#[cfg(test)]
mod tests;

/// The code, op, reason, hint and pointer of one diagnostic a test received.
struct Observed<'a> {
    code: &'a str,
    op: &'a str,
    reason: &'a str,
    hint: &'a str,
    pointer: Option<&'a str>,
}

/// What the two pages say: the `hint` and `pointer` cells of each row of the
/// tables of `op_invalid` and `op_refused` (by code and reason), and the
/// reasons that the `Faults` and `Refusals` lines of each op section list.
struct Pages {
    rows: BTreeMap<(String, String), (String, String)>,
    lists: BTreeMap<String, Vec<String>>,
}

static PAGES: LazyLock<Pages> = LazyLock::new(|| {
    let body = |name: &str| {
        page(&format!("xlsx-graft://reference/{name}"))
            .unwrap()
            .body()
    };
    Pages::parse(body("diagnostics-write"), body("write-ops-cell-rules"))
});

/// Asserts that the pages allow the diagnostic `diagnostic` of a report.
pub(in crate::write) fn assert_allowed(diagnostic: &Value) {
    let text = |value: &Value| value.as_str().unwrap_or("").to_owned();
    let args = &diagnostic["args"];
    let observed = Observed {
        code: &text(&diagnostic["code"]),
        op: &text(&args["op"]),
        reason: &text(&args["reason"]),
        hint: &text(&args["hint"]),
        pointer: diagnostic["location"]["pointer"].as_str(),
    };
    if let Err(message) = allowed(&observed, &PAGES) {
        panic!("{message}: {diagnostic}");
    }
}

/// Asserts that the pages allow the `op_refused` diagnostic of `op` with the
/// reason, hint and pointer given.
pub(in crate::write) fn assert_refusal_allowed(op: &str, reason: &str, hint: &str, pointer: &str) {
    let observed = Observed {
        code: "op_refused",
        op,
        reason,
        hint,
        pointer: Some(pointer),
    };
    if let Err(message) = allowed(&observed, &PAGES) {
        panic!("{message}");
    }
}

fn ensure(ok: bool, message: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message()) }
}

/// Whether `word` is one of the words of `cell`, which are separated by
/// characters that are not letters.
fn has_word(cell: &str, word: &str) -> bool {
    cell.split(|c: char| !c.is_alphabetic()).any(|w| w == word)
}

fn is_only(cell: &str, word: &str) -> bool {
    cell.trim() == word
}

/// Whether the pages allow `observed`, or what to fix in them.
fn allowed(observed: &Observed, pages: &Pages) -> Result<(), String> {
    let Observed {
        code, op, reason, ..
    } = *observed;
    if !matches!(code, "op_invalid" | "op_refused") {
        return Ok(());
    }
    let Some((hint, pointer)) = pages.rows.get(&(code.to_owned(), reason.to_owned())) else {
        return Err(format!(
            "pages/diagnostics-write.md: the table under \"## {code}\" has no row for the reason `{reason}`"
        ));
    };
    let row = format!("pages/diagnostics-write.md: the row `{reason}` under \"## {code}\"");
    let observed_pointer = observed.pointer;
    match observed_pointer {
        None => ensure(has_word(pointer, "none"), || {
            format!(
                "{row} has the pointer cell \"{pointer}\" but the diagnostic has no pointer; the cell must say `none`"
            )
        })?,
        Some("") => ensure(!is_only(pointer, "none"), || {
            format!(
                "{row} has the pointer cell \"{pointer}\" but the diagnostic has the pointer \"\"; the cell must not be only `none`"
            )
        })?,
        Some(value) => ensure(
            !is_only(pointer, "none") && !is_only(pointer, "empty"),
            || {
                format!(
                    "{row} has the pointer cell \"{pointer}\" but the diagnostic has the pointer \"{value}\"; the cell must be neither only `none` nor only `empty`"
                )
            },
        )?,
    }
    let observed_hint = observed.hint;
    if observed_hint.is_empty() {
        ensure(has_word(hint, "empty"), || {
            format!(
                "{row} has the hint cell \"{hint}\" but the diagnostic has an empty hint; the cell must say `empty`"
            )
        })?;
    } else {
        ensure(!is_only(hint, "empty"), || {
            format!(
                "{row} has the hint cell \"{hint}\" but the diagnostic has the hint \"{observed_hint}\"; the cell must not be only `empty`"
            )
        })?;
    }
    let Some(names) = pages.lists.get(op) else {
        return Ok(());
    };
    let listed =
        names.iter().any(
            |name| match name.strip_suffix('*').filter(|p| p.ends_with('_')) {
                Some(prefix) => reason.starts_with(prefix),
                None => name == reason,
            },
        );
    ensure(listed, || {
        format!(
            "pages/write-ops-cell-rules.md: the section \"## {op}\" lists `{reason}` in neither its `Faults` nor its `Refusals` line"
        )
    })
}

impl Pages {
    fn parse(diagnostics: &str, cell_rules: &str) -> Pages {
        let mut rows = BTreeMap::new();
        for (code, lines) in sections(diagnostics) {
            if !matches!(code.as_str(), "op_invalid" | "op_refused") {
                continue;
            }
            let table = lines
                .into_iter()
                .skip_while(|line| !line.starts_with("| ---"))
                .skip(1)
                .take_while(|line| line.starts_with('|'));
            for line in table {
                let cells: Vec<&str> = line
                    .trim()
                    .trim_matches('|')
                    .split('|')
                    .map(str::trim)
                    .collect();
                assert_eq!(cells.len(), 4, "a row of the table of {code}: {line}");
                let reason = cells[0].trim_matches('`').to_owned();
                let cells = (cells[2].to_owned(), cells[3].to_owned());
                assert!(
                    rows.insert((code.clone(), reason.clone()), cells).is_none(),
                    "pages/diagnostics-write.md has two rows for {code} `{reason}`"
                );
            }
        }
        let lists = sections(cell_rules)
            .into_iter()
            .map(|(op, lines)| {
                let names = lines
                    .into_iter()
                    .filter(|line| {
                        line.starts_with("- Faults: ") || line.starts_with("- Refusals: ")
                    })
                    .flat_map(listed)
                    .collect();
                (op, names)
            })
            .collect();
        Pages { rows, lists }
    }
}

/// The sections `## <heading>` of `body`: the heading and the lines below it
/// up to the next heading. A `## ` line inside a ``` fence is not a heading;
/// the lines inside a fence are kept as lines of the section.
fn sections(body: &str) -> Vec<(String, Vec<&str>)> {
    let mut found: Vec<(String, Vec<&str>)> = Vec::new();
    let mut fenced = false;
    for line in body.lines() {
        fenced ^= line.trim_start().starts_with("```");
        match (fenced, line.strip_prefix("## "), found.last_mut()) {
            (false, Some(heading), _) => found.push((heading.trim().to_owned(), Vec::new())),
            (_, _, Some((_, lines))) => lines.push(line),
            _ => {}
        }
    }
    found
}

/// The words of `line` in backticks that are outside parentheses: the reasons
/// of a `Faults` or `Refusals` line.
fn listed(line: &str) -> Vec<String> {
    let (mut depth, mut open, mut word) = (0_usize, false, String::new());
    let mut found = Vec::new();
    for c in line.chars() {
        match c {
            '`' if open => {
                open = false;
                let closed = std::mem::take(&mut word);
                found.extend((depth == 0).then_some(closed));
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
