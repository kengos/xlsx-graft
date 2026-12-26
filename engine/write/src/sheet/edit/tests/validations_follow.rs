//! The formulas of the rules added to a sheet follow the renames and deletes
//! the structure edit makes after the rule was added: in a sheet of the
//! workbook (`SheetEdit`) and in a sheet the caller writes new
//! (`DataValidations`).

mod properties;

use super::validations::{plain, rule};
use super::validations_x14::{ext, item, list};
use super::{SHEET, package, part, sheet, zip};
use crate::sheet::{
    Bound, Comparison, DataValidation, DataValidationsWriter, ListSource, SheetEdit, Sqref,
    ValidationKind, ValidationRule,
};
use crate::structure::{SheetChanges, StructureEdit};
use crate::{PackageEdit, WriteError, WriteLimits};
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;

use super::r;

/// The structure edit and the edit of the sheet `Alpha` that `act` calls.
struct Session<'a, 'r> {
    structure: &'a mut StructureEdit<'r>,
    sheet: &'a mut SheetEdit,
}

impl Session<'_, '_> {
    /// Adds `validation` to `Alpha` as the rule of the op on line `line`,
    /// after the renames and deletes made so far.
    fn add(&mut self, validation: DataValidation, line: u64) {
        let validation = validation.added_after(self.structure.change_count(), line);
        let added = self
            .sheet
            .add_data_validation(&validation, &mut MemorySpools);
        added.unwrap();
    }

    fn rename(&mut self, old: &str, new: &str) {
        self.structure.rename_sheet(old, new).unwrap();
    }
}

/// Writes a workbook of the sheets `Alpha` (with `body` in its worksheet),
/// `Beta` and `Gamma`, after the calls of `act`, the sheet edit given the
/// changes of the structure edit when `follow`: the worksheet of `Alpha`, or
/// the error of `finish`.
fn saved_with(
    body: &str,
    limits: &WriteLimits,
    follow: bool,
    act: impl FnOnce(&mut Session<'_, '_>),
) -> Result<String, WriteError> {
    let alpha = sheet(body);
    let empty = sheet("<sheetData/>");
    let mut package = package(zip(&[&alpha, &empty, &empty], &[]));
    let mut diagnostics = Diagnostics::new();
    let structure = StructureEdit::open(&mut package, limits, &mut diagnostics);
    let mut structure = structure.unwrap().unwrap();
    let opened = SheetEdit::open(&mut package, &part(SHEET), limits, &mut diagnostics);
    let mut sheet_edit = opened.unwrap().unwrap();
    act(&mut Session {
        structure: &mut structure,
        sheet: &mut sheet_edit,
    });
    if follow {
        sheet_edit.follow_sheet_changes(structure.sheet_changes());
    }
    let mut edit = PackageEdit::new(package);
    structure.apply(&mut edit).unwrap();
    sheet_edit.apply(&mut edit).unwrap();
    let written = edit.finish(
        crate::tests::Sink::default(),
        &mut MemorySpools,
        limits,
        &mut diagnostics,
    )?;
    assert!(diagnostics.records().is_empty());
    Ok(super::Output {
        bytes: written.unwrap().bytes,
    }
    .sheet())
}

/// The worksheet of `Alpha`, empty before, after `act`.
fn saved(act: impl FnOnce(&mut Session<'_, '_>)) -> String {
    saved_with("<sheetData/>", &WriteLimits::default(), true, act).unwrap()
}

/// The worksheet with the x14 list of `items`.
fn extension(items: &[String]) -> String {
    let list = list(items.len(), &items.concat());
    sheet(&format!("<sheetData/><extLst>{}</extLst>", ext(&list)))
}

/// The data validations of a new sheet after the calls of `act`, which
/// changes a workbook of `Alpha`, `Beta` and `Gamma` and adds the rules: the
/// XML of `write` and then of `write_extension`. Both are written twice, and
/// the bytes must be the same.
fn new_sheet(
    act: impl FnOnce(&mut StructureEdit<'_>, &mut DataValidationsWriter<'_>),
) -> Result<String, WriteError> {
    let empty = sheet("<sheetData/>");
    let mut package = package(zip(&[&empty, &empty, &empty], &[]));
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let structure = StructureEdit::open(&mut package, &limits, &mut diagnostics);
    let mut structure = structure.unwrap().unwrap();
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, 0);
    act(&mut structure, &mut writer);
    let mut validations = writer.finish();
    validations.follow_sheet_changes(structure.sheet_changes());
    let mut written = Vec::new();
    for _ in 0..2 {
        let mut xml = Vec::new();
        validations.write(&mut xml)?;
        validations.write_extension(&mut xml)?;
        written.push(String::from_utf8(xml).unwrap());
    }
    assert_eq!(written[0], written[1]);
    Ok(written.remove(0))
}

/// Pushes `validation` as the rule of the op on line `line`.
fn push(
    structure: &StructureEdit<'_>,
    writer: &mut DataValidationsWriter<'_>,
    validation: DataValidation,
    line: u64,
) {
    writer
        .push(&validation.added_after(structure.change_count(), line))
        .unwrap();
}

/// The rule of `kind` over `cell` of the sheet `Alpha`.
fn of_kind(cell: &str, kind: ValidationKind) -> DataValidation {
    let stated = ValidationRule {
        sqref: Sqref::from(r(cell)),
        kind,
        allow_blank: false,
        prompt: None,
        alert: None,
    };
    DataValidation::new(&stated, "Alpha", DateSystem::Base1900).unwrap()
}

/// The list rule of the formula `source` over `cell`.
fn list_of(cell: &str, source: &str) -> DataValidation {
    let source = ListSource::Formula(source.to_owned());
    of_kind(
        cell,
        ValidationKind::List {
            source,
            dropdown: true,
        },
    )
}

/// The `x14:dataValidation` of [`list_of`].
fn list_item(cell: &str, formula: &str) -> String {
    format!(
        r#"<x14:dataValidation type="list" showDropDown="1"><x14:formula1><xm:f>{formula}</xm:f></x14:formula1><xm:sqref>{cell}</xm:sqref></x14:dataValidation>"#
    )
}

#[test]
fn a_structure_edit_counts_its_renames_and_deletes() {
    let empty = sheet("<sheetData/>");
    let mut package = package(zip(&[&empty, &empty, &empty], &[]));
    let limits = WriteLimits::default();
    let structure = StructureEdit::open(&mut package, &limits, &mut Diagnostics::new());
    let mut structure = structure.unwrap().unwrap();
    let mut counts = vec![structure.change_count()];
    structure.rename_sheet("Beta", "Bee").unwrap();
    counts.push(structure.change_count());
    structure.add_sheet("Delta", None, None).unwrap();
    structure.move_sheet("Delta", 0).unwrap();
    counts.push(structure.change_count());
    structure.delete_sheet("Gamma").unwrap();
    counts.push(structure.change_count());
    assert_eq!(counts, [0, 1, 1, 2]);
    let _: SheetChanges = structure.sheet_changes();
}

#[test]
fn a_rename_of_the_sheet_named_is_written_quoted_and_escaped() {
    for (new, written) in [
        ("Delta", "Delta!A1"),
        ("Q4 data", "'Q4 data'!A1"),
        ("R&D's", "'R&amp;D''s'!A1"),
    ] {
        let got = saved(|session| {
            session.add(rule("A1", "Beta!A1"), 3);
            session.rename("Beta", new);
        });
        assert_eq!(got, extension(&[item("A1", written)]), "{new}");
        let got = new_sheet(|structure, writer| {
            push(structure, writer, rule("A1", "Beta!A1"), 3);
            structure.rename_sheet("Beta", new).unwrap();
        });
        assert_eq!(got.unwrap(), ext(&list(1, &item("A1", written))), "{new}");
    }
}

#[test]
fn a_reference_the_writer_put_the_own_sheet_in_front_of_follows_its_rename() {
    let got = saved(|session| {
        session.add(rule("A1", "A1+Beta!B1"), 1);
        session.add(rule("A2", "Alpha!C1"), 2);
        session.rename("Alpha", "My Sheet");
    });
    let items = [
        item("A1", "'My Sheet'!A1+Beta!B1"),
        item("A2", "'My Sheet'!C1"),
    ];
    assert_eq!(got, extension(&items));
    let got = new_sheet(|structure, writer| {
        push(structure, writer, rule("A1", "A1+Beta!B1"), 1);
        push(structure, writer, rule("A2", "Alpha!C1"), 2);
        structure.rename_sheet("Alpha", "My Sheet").unwrap();
    });
    assert_eq!(got.unwrap(), ext(&list(2, &items.concat())));
}

/// Takes a rule, and the rename (old and new name) to make after it.
type AddThenRename<'a> = &'a mut dyn FnMut(DataValidation, Option<(&str, &str)>);

#[test]
fn two_sheets_that_swap_names_rewrite_only_the_rules_added_before_each_rename() {
    let rules = |add: AddThenRename<'_>| {
        add(rule("A1", "Beta!A1"), Some(("Beta", "Temp")));
        add(rule("A2", "Gamma!A1"), Some(("Gamma", "Beta")));
        add(rule("A3", "Temp!A1"), Some(("Temp", "Gamma")));
        add(rule("A4", "Beta!A1"), None);
    };
    let items = [
        item("A1", "Gamma!A1"),
        item("A2", "Beta!A1"),
        item("A3", "Gamma!A1"),
        item("A4", "Beta!A1"),
    ];
    let got = saved(|session| {
        rules(&mut |validation, rename| {
            session.add(validation, 1);
            if let Some((old, new)) = rename {
                session.rename(old, new);
            }
        });
    });
    assert_eq!(got, extension(&items));
    let got = new_sheet(|structure, writer| {
        rules(&mut |validation, rename| {
            push(structure, writer, validation, 1);
            if let Some((old, new)) = rename {
                structure.rename_sheet(old, new).unwrap();
            }
        });
    });
    assert_eq!(got.unwrap(), ext(&list(4, &items.concat())));
}

#[test]
fn a_rule_added_after_a_rename_is_written_as_it_is() {
    let got = saved(|session| {
        session.rename("Beta", "Delta");
        session.add(rule("A1", "Beta!A1"), 1);
    });
    assert_eq!(got, extension(&[item("A1", "Beta!A1")]));
    let got = new_sheet(|structure, writer| {
        structure.rename_sheet("Beta", "Delta").unwrap();
        push(structure, writer, rule("A1", "Beta!A1"), 1);
    });
    assert_eq!(got.unwrap(), ext(&list(1, &item("A1", "Beta!A1"))));
}

/// A list, a custom formula and the two bounds of a whole number, each
/// naming `Beta`.
fn naming_beta() -> [DataValidation; 3] {
    let between = Comparison::Between {
        min: Bound::Formula("Beta!A1".to_owned()),
        max: Bound::Formula("Gamma!A1".to_owned()),
    };
    [
        list_of("A1", "Beta!$A$1:$A$3"),
        rule("A2", "Beta!A1>Gamma!A1"),
        of_kind("A3", ValidationKind::Whole(between)),
    ]
}

/// The elements of [`naming_beta`] after `Beta` is deleted.
fn without_beta() -> [String; 3] {
    [
        list_item("A1", "#REF!"),
        item("A2", "#REF!&gt;Gamma!A1"),
        r#"<x14:dataValidation type="whole"><x14:formula1><xm:f>#REF!</xm:f></x14:formula1><x14:formula2><xm:f>Gamma!A1</xm:f></x14:formula2><xm:sqref>A3</xm:sqref></x14:dataValidation>"#.to_owned(),
    ]
}

#[test]
fn a_delete_of_the_sheet_named_writes_ref_even_when_a_sheet_takes_the_name_again() {
    for again in [false, true] {
        let act = |structure: &mut StructureEdit<'_>| {
            structure.delete_sheet("Beta").unwrap();
            if again {
                structure.add_sheet("Beta", None, None).unwrap();
            }
        };
        let got = saved(|session| {
            for validation in naming_beta() {
                session.add(validation, 1);
            }
            act(session.structure);
        });
        assert_eq!(got, extension(&without_beta()), "{again}");
        let got = new_sheet(|structure, writer| {
            for validation in naming_beta() {
                push(structure, writer, validation, 1);
            }
            act(structure);
        });
        assert_eq!(got.unwrap(), ext(&list(3, &without_beta().concat())));
    }
}

#[test]
fn a_move_alone_changes_no_formula() {
    let got = saved(|session| {
        session.add(rule("A1", "Beta!A1"), 1);
        session.structure.move_sheet("Beta", 0).unwrap();
    });
    assert_eq!(got, extension(&[item("A1", "Beta!A1")]));
    let got = new_sheet(|structure, writer| {
        push(structure, writer, rule("A1", "Beta!A1"), 1);
        structure.move_sheet("Beta", 0).unwrap();
    });
    assert_eq!(got.unwrap(), ext(&list(1, &item("A1", "Beta!A1"))));
}

#[test]
fn a_sheet_named_before_it_exists_follows_the_rename_after_it_is_added() {
    let got = saved(|session| {
        session.add(rule("A1", "Later!A1"), 1);
        session.structure.add_sheet("Later", None, None).unwrap();
        session.rename("Later", "Soon");
    });
    assert_eq!(got, extension(&[item("A1", "Soon!A1")]));
    let got = new_sheet(|structure, writer| {
        push(structure, writer, rule("A1", "Later!A1"), 1);
        structure.add_sheet("Later", None, None).unwrap();
        structure.rename_sheet("Later", "Soon").unwrap();
    });
    assert_eq!(got.unwrap(), ext(&list(1, &item("A1", "Soon!A1"))));
}

#[test]
fn a_plain_rule_is_the_same_bytes_whatever_is_renamed() {
    let got = saved(|session| {
        session.add(rule("A1", "A1>0"), 1);
        session.rename("Alpha", "Delta");
    });
    let expected = sheet(&format!(
        r#"<sheetData/><dataValidations count="1">{}</dataValidations>"#,
        plain("A1", "A1&gt;0")
    ));
    assert_eq!(got, expected);
    let got = new_sheet(|structure, writer| {
        push(structure, writer, rule("A1", "A1>0"), 1);
        structure.rename_sheet("Alpha", "Delta").unwrap();
    });
    assert_eq!(
        got.unwrap(),
        format!(
            r#"<dataValidations count="1">{}</dataValidations>"#,
            plain("A1", "A1&gt;0")
        )
    );
}

#[test]
fn write_puts_no_mark_in_the_formulas() {
    let marked = rule("A1", "Beta!A1").added_after(0, 1);
    let mut xml = Vec::new();
    marked.write(&mut xml, "").unwrap();
    assert_eq!(String::from_utf8(xml).unwrap(), item("A1", "Beta!A1"));
}

#[test]
fn a_rule_is_written_without_a_mark_when_no_changes_are_given() {
    let got = saved_with("<sheetData/>", &WriteLimits::default(), false, |session| {
        session.add(rule("A1", "Beta!A1"), 1);
        session.rename("Beta", "Delta");
    });
    assert_eq!(got.unwrap(), extension(&[item("A1", "Beta!A1")]));
    let empty = sheet("<sheetData/>");
    let mut package = package(zip(&[&empty], &[]));
    let limits = WriteLimits::default();
    let structure = StructureEdit::open(&mut package, &limits, &mut Diagnostics::new());
    let structure = structure.unwrap().unwrap();
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, 1 << 20);
    push(&structure, &mut writer, rule("A1", "Beta!A1"), 1);
    let mut xml = Vec::new();
    writer.finish().write_extension(&mut xml).unwrap();
    assert_eq!(
        String::from_utf8(xml).unwrap(),
        ext(&list(1, &item("A1", "Beta!A1")))
    );
}

/// A sheet name of 27 characters, which a formula writes without quotes.
const LONG_NAME: &str = "NNNNNNNNNNNNNNNNNNNNNNNNNNN";

/// A formula of 264 references to `Beta` and then `tail`: once `Beta` is
/// renamed to [`LONG_NAME`], 8,183 UTF-16 code units and `tail`.
fn long_formula(tail: &str) -> String {
    format!("{}{tail}", vec!["Beta!A1"; 264].join("+"))
}

#[test]
fn a_formula_of_8192_code_units_after_a_rename_is_written_and_one_of_8193_is_refused() {
    // The character of each tail is two UTF-16 code units.
    let (fits, too_long) = ("+111&\"\u{20BB7}\"", "+1111&\"\u{20BB7}\"");
    for (tail, units) in [(fits, 8_192), (too_long, 8_193)] {
        let formula = long_formula(tail);
        let renamed = formula.replace("Beta", LONG_NAME);
        assert_eq!(renamed.encode_utf16().count(), units);
        let written = renamed.replace('&', "&amp;");
        let limits = WriteLimits::default();
        let got = saved_with("<sheetData/>", &limits, true, |session| {
            session.add(rule("A1", &formula), 7);
            session.rename("Beta", LONG_NAME);
        });
        let new = new_sheet(|structure, writer| {
            push(structure, writer, rule("A1", &formula), 7);
            structure.rename_sheet("Beta", LONG_NAME).unwrap();
        });
        if units == 8_192 {
            assert_eq!(got.unwrap(), extension(&[item("A1", &written)]));
            assert_eq!(new.unwrap(), ext(&list(1, &item("A1", &written))));
        } else {
            for error in [got.unwrap_err(), new.unwrap_err()] {
                assert!(
                    matches!(
                        error,
                        WriteError::RuleFormulaTooLong {
                            line: 7,
                            limit: 8_192
                        }
                    ),
                    "{error:?}"
                );
            }
        }
    }
}

#[test]
fn a_formula_that_a_delete_makes_longer_than_8192_code_units_is_refused() {
    // 8,189 code units; with `#REF!` for each `S!A1`, 9,827.
    let formula = vec!["S!A1"; 1_638].join("+");
    let limits = WriteLimits::default();
    let got = saved_with("<sheetData/>", &limits, true, |session| {
        session.rename("Beta", "S");
        session.add(rule("A1", &formula), 3);
        session.structure.delete_sheet("S").unwrap();
    });
    let new = new_sheet(|structure, writer| {
        structure.rename_sheet("Beta", "S").unwrap();
        push(structure, writer, rule("A1", &formula), 3);
        structure.delete_sheet("S").unwrap();
    });
    for error in [got.unwrap_err(), new.unwrap_err()] {
        assert!(
            matches!(
                error,
                WriteError::RuleFormulaTooLong {
                    line: 3,
                    limit: 8_192
                }
            ),
            "{error:?}"
        );
    }
}

#[test]
fn only_the_references_of_a_formula_follow_not_its_text_or_its_escapes() {
    let cases = [
        (
            "\"Beta!A1 _x0041_ <&\r\u{1}\"=Beta!A1",
            "\"Beta!A1 _x005F_x0041_ &lt;&amp;&#13;_x0001_\"=Beta!A1",
            "\"Beta!A1 _x005F_x0041_ &lt;&amp;&#13;_x0001_\"=Delta!A1",
        ),
        // Text that reads as XML references stays text.
        (
            "\"&lt;&#13;\"=Beta!A1",
            "\"&amp;lt;&amp;#13;\"=Beta!A1",
            "\"&amp;lt;&amp;#13;\"=Delta!A1",
        ),
    ];
    for (formula, kept, renamed) in cases {
        for (new, written) in [(None, kept), (Some("Delta"), renamed)] {
            let got = saved(|session| {
                session.add(rule("A1", formula), 1);
                if let Some(new) = new {
                    session.rename("Beta", new);
                }
            });
            assert_eq!(got, extension(&[item("A1", written)]), "{written}");
            let got = new_sheet(|structure, writer| {
                push(structure, writer, rule("A1", formula), 1);
                if let Some(new) = new {
                    structure.rename_sheet("Beta", new).unwrap();
                }
            });
            assert_eq!(
                got.unwrap(),
                ext(&list(1, &item("A1", written))),
                "{written}"
            );
        }
    }
}

#[test]
fn rules_kept_in_a_spool_follow_a_rename() {
    let cells: Vec<String> = (10_000..10_100).map(|row| format!("B{row}")).collect();
    let items = |name: &str| -> Vec<String> {
        (cells.iter())
            .map(|cell| item(cell, &format!("{name}!A1")))
            .collect()
    };
    let limits = WriteLimits {
        part_spill_bytes: 0,
        ..WriteLimits::default()
    };
    let got = saved_with("<sheetData/>", &limits, true, |session| {
        for cell in &cells {
            session.add(rule(cell, "Beta!A1"), 1);
        }
        session.rename("Beta", "Delta");
    });
    assert_eq!(got.unwrap(), extension(&items("Delta")));
    let got = new_sheet(|structure, writer| {
        for cell in &cells {
            push(structure, writer, rule(cell, "Beta!A1"), 1);
        }
        structure.rename_sheet("Beta", "Delta").unwrap();
    });
    assert_eq!(got.unwrap(), ext(&list(100, &items("Delta").concat())));
}

#[test]
fn the_rules_of_the_part_and_those_added_are_each_rewritten_once() {
    let body = format!(
        "<sheetData/><extLst>{}</extLst>",
        ext(&list(1, &item("C1", "Beta!A1")))
    );
    let got = saved_with(&body, &WriteLimits::default(), true, |session| {
        session.add(rule("A1", "Gamma!A1"), 1);
        session.rename("Beta", "Temp");
        session.rename("Gamma", "Beta");
        session.rename("Temp", "Gamma");
    });
    let items = [item("C1", "Gamma!A1"), item("A1", "Beta!A1")];
    assert_eq!(got.unwrap(), extension(&items));
}

#[test]
fn an_added_rule_that_is_removed_is_not_written() {
    let removing = |ranges: &[&str], body: &str| {
        saved_with(body, &WriteLimits::default(), true, |session| {
            session.add(rule("A1", "Beta!A1"), 1);
            session.add(rule("A2", "Beta!A2"), 2);
            for range in ranges {
                session.sheet.remove_data_validations(r(range)).unwrap();
            }
            session.rename("Beta", "Delta");
        })
        .unwrap()
    };
    let got = removing(&["A1"], "<sheetData/>");
    assert_eq!(got, extension(&[item("A2", "Delta!A2")]));
    let got = removing(&["A1:A2"], "<sheetData/>");
    assert_eq!(got, sheet("<sheetData/>"));
}

#[test]
fn an_output_that_fails_in_a_rewritten_formula_fails_the_call() {
    let empty = sheet("<sheetData/>");
    let mut package = package(zip(&[&empty, &empty], &[]));
    let limits = WriteLimits::default();
    let structure = StructureEdit::open(&mut package, &limits, &mut Diagnostics::new());
    let mut structure = structure.unwrap().unwrap();
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, 1 << 20);
    push(&structure, &mut writer, rule("A1", "Beta!A1"), 1);
    structure.rename_sheet("Beta", "Delta").unwrap();
    let mut validations = writer.finish();
    validations.follow_sheet_changes(structure.sheet_changes());
    let whole = ext(&list(1, &item("A1", "Delta!A1")));
    // The output takes what is before the formula and no byte of it.
    let mut full = crate::tests::Sink::failing_after(whole.find("Delta!A1").unwrap());
    let error = validations.write_extension(&mut full).unwrap_err();
    assert!(matches!(error, WriteError::Io(_)), "{error:?}");
    assert_eq!(full.bytes, whole.split_at(full.bytes.len()).0.as_bytes());
}

#[test]
fn a_formula_with_an_unclosed_parenthesis_follows_a_rename_and_a_delete() {
    let added = || rule("A1", "SUM(Beta!A1");
    for (delete, written) in [(false, "SUM(Delta!A1"), (true, "SUM(#REF!")] {
        let got = saved(|session| {
            session.add(added(), 3);
            if delete {
                session.structure.delete_sheet("Beta").unwrap();
            } else {
                session.rename("Beta", "Delta");
            }
        });
        assert_eq!(got, extension(&[item("A1", written)]), "{written}");
        let got = new_sheet(|structure, writer| {
            push(structure, writer, added(), 3);
            if delete {
                structure.delete_sheet("Beta").unwrap();
            } else {
                structure.rename_sheet("Beta", "Delta").unwrap();
            }
        });
        assert_eq!(got.unwrap(), ext(&list(1, &item("A1", written))));
    }
}
