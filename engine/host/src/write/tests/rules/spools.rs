//! The scratch storage of the data validations of a session: how many spools
//! the XML of the rules of several sheets is appended to, and the worksheet
//! parts written when the ops of the sheets alternate. The rules are moved to
//! a spool from the first byte (`part_spill_bytes` 0), and each formula is
//! long enough that the XML of one rule passes the 8 KiB write buffer of its
//! list, so that each rule is appended to the spool as it is added.

use super::written::{ADDED_HEAD, EXT_OPEN};
use super::{OPEN, SAVE, workbook};
use crate::policy::Policy;
use crate::support::{json, zip_entry};
use crate::write::{WriteLimits, WriteRequest, write_bytes};
use serde_json::json;
use std::cell::RefCell;
use std::io::{self, Cursor};
use std::rc::Rc;
use xlsx_graft_spool::{MemorySpool, Spool, SpoolFactory};

/// For each spool made, whether the XML of a data validation was appended to
/// it.
#[derive(Default)]
struct Watched(Rc<RefCell<Vec<bool>>>);

struct WatchedSpool {
    inner: MemorySpool,
    made: Rc<RefCell<Vec<bool>>>,
    index: usize,
}

impl Spool for WatchedSpool {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        let text = String::from_utf8_lossy(bytes);
        if text.contains("dataValidation ") {
            self.made.borrow_mut()[self.index] = true;
        }
        self.inner.append(bytes)
    }

    fn read_exact_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.inner.read_exact_at(offset, buf)
    }
}

impl SpoolFactory for Watched {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        let index = self.0.borrow().len();
        self.0.borrow_mut().push(false);
        Ok(Box::new(WatchedSpool {
            inner: MemorySpool::new(),
            made: Rc::clone(&self.0),
            index,
        }))
    }
}

/// The workbook the session `lines` over [`workbook`] saves, and how many of
/// the spools made were given the XML of a data validation.
fn saved(lines: &[String]) -> (Vec<u8>, usize) {
    let ops = lines.join("\n") + "\n";
    let mut reader = Cursor::new(ops.as_bytes());
    let mut salt = || Ok([0; 16]);
    let mut limits = WriteLimits::default();
    limits.edit.part_spill_bytes = 0;
    let request = WriteRequest {
        ops: &mut reader,
        policy: &Policy::default(),
        limits,
        salt: &mut salt,
    };
    let mut spools = Watched::default();
    let (report, bytes) = write_bytes(request, Some(&workbook()), &mut spools);
    let report = json(&report.to_json().unwrap());
    assert_eq!(
        (&report["ok"], &report["diagnostics"]),
        (&json!(true), &json!([])),
        "{report}"
    );
    let holding = spools.0.borrow().iter().filter(|held| **held).count();
    (bytes.unwrap(), holding)
}

/// A formula of more than 8,000 characters that starts with `start`.
fn long(start: &str) -> String {
    format!("{start}{}", "+1".repeat(4085))
}

fn op(sheet: &str, range: &str, formula: &str) -> String {
    format!(
        r#"{{"op":"dataValidation","sheet":"{sheet}","range":"{range}","type":"custom","formula":"{formula}"}}"#
    )
}

/// The `dataValidations` of the custom rules `rules` (range and formula) and,
/// when `x14` is not empty, the `extLst` of the rules of `x14`.
fn rules_xml(rules: &[(&str, String)], x14: &[(&str, String)]) -> String {
    let plain: String = rules
        .iter()
        .map(|(range, formula)| {
            format!(
                r#"<dataValidation type="custom" allowBlank="1" showErrorMessage="1" sqref="{range}"><formula1>{formula}</formula1></dataValidation>"#
            )
        })
        .collect();
    let plain = format!(
        r#"<dataValidations count="{}">{plain}</dataValidations>"#,
        rules.len()
    );
    if x14.is_empty() {
        return plain;
    }
    let items: String = x14
        .iter()
        .map(|(range, formula)| {
            format!(
                r#"<x14:dataValidation type="custom" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>{formula}</xm:f></x14:formula1><xm:sqref>{range}</xm:sqref></x14:dataValidation>"#
            )
        })
        .collect();
    format!(
        r#"{plain}{EXT_OPEN}<x14:dataValidations count="{}">{items}</x14:dataValidations></ext></extLst>"#,
        x14.len()
    )
}

/// The worksheet part of a sheet added to the opened workbook, which has no
/// `sheetFormatPr`, with `rules` after its empty `sheetData`.
fn added_part(rules: &str) -> String {
    let head = ADDED_HEAD.replace(r#"<sheetFormatPr defaultRowHeight="15"/>"#, "");
    format!("{head}{rules}</worksheet>")
}

fn part(book: &[u8], number: u8) -> String {
    zip_entry(book, &format!("xl/worksheets/sheet{number}.xml")).unwrap()
}

/// The worksheet part of `Data` of [`workbook`] with `rules`.
fn had_part(rules: &str) -> String {
    format!(
        r#"<worksheet xmlns="{}"><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>{rules}</worksheet>"#,
        super::NS
    )
}

fn add(sheet: &str) -> String {
    format!(r#"{{"op":"addSheet","name":"{sheet}"}}"#)
}

#[test]
fn the_rules_of_every_sheet_that_move_to_a_spool_are_appended_to_one_spool() {
    let mut lines = vec![OPEN.to_owned(), add("S"), add("T"), add("U")];
    for (sheet, start) in [("S", "1"), ("T", "2"), ("U", "3"), ("Data", "4")] {
        lines.push(op(sheet, "A1", &long(start)));
    }
    lines.push(SAVE.to_owned());
    let (book, holding) = saved(&lines);
    assert_eq!(holding, 1);
    for (number, start) in [(2, "1"), (3, "2"), (4, "3")] {
        assert_eq!(
            part(&book, number),
            added_part(&rules_xml(&[("A1", long(start))], &[]))
        );
    }
    assert_eq!(
        part(&book, 1),
        had_part(&rules_xml(&[("A1", long("4"))], &[]))
    );
}

#[test]
fn the_ops_of_several_sheets_that_alternate_give_each_sheet_its_own_rules_in_order() {
    let mut lines = vec![OPEN.to_owned(), add("S"), add("T")];
    // In turn: a rule of each sheet that names no sheet, then one that does.
    for (row, sheet_name) in [(1, ""), (2, "Data!A1+"), (3, ""), (4, "Data!A1+")] {
        for (index, sheet) in ["S", "T", "Data"].into_iter().enumerate() {
            let start = format!("{sheet_name}{index}{row}");
            lines.push(op(sheet, &format!("A{row}"), &long(&start)));
        }
    }
    lines.push(SAVE.to_owned());
    let (book, _) = saved(&lines);
    let rules = |index: usize| {
        let formula = |row: u8, named: &str| long(&format!("{named}{index}{row}"));
        rules_xml(
            &[("A1", formula(1, "")), ("A3", formula(3, ""))],
            &[
                ("A2", formula(2, "Data!A1+")),
                ("A4", formula(4, "Data!A1+")),
            ],
        )
    };
    assert_eq!(part(&book, 2), added_part(&rules(0)));
    assert_eq!(part(&book, 3), added_part(&rules(1)));
    assert_eq!(part(&book, 1), had_part(&rules(2)));
}
