//! `DataValidationsWriter` and `DataValidations`: the two lists written, the
//! order and the count of each, what is held in memory or in a spool, and the
//! failures.

use super::range;
use super::validation_elements::{made, rule};
use crate::WriteError;
use crate::sheet::{
    DataValidation, DataValidations, DataValidationsWriter, ListSource, SheetError, Sqref,
    ValidationKind,
};
use crate::tests::{Sink, Unreadables};
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use xlsx_graft_spool::{MemorySpool, MemorySpools, Spool, SpoolFactory};

const PLAIN_A: &str =
    r#"<dataValidation type="custom" sqref="A1"><formula1>1</formula1></dataValidation>"#;
const PLAIN_B: &str =
    r#"<dataValidation type="custom" sqref="A2"><formula1>2</formula1></dataValidation>"#;
const EXTENSION_A: &str = r#"<x14:dataValidation type="custom"><x14:formula1><xm:f>S!A1</xm:f></x14:formula1><xm:sqref>A3</xm:sqref></x14:dataValidation>"#;
const EXTENSION_B: &str = r#"<x14:dataValidation type="custom"><x14:formula1><xm:f>S!A2</xm:f></x14:formula1><xm:sqref>A4</xm:sqref></x14:dataValidation>"#;

const EXT_START: &str = r#"<ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">"#;

/// The custom rule of `formula` over the cell `cell`.
fn custom_at(formula: &str, cell: &str) -> DataValidation {
    let mut stated = rule(ValidationKind::Custom(formula.to_owned()));
    stated.sqref = Sqref::from(range(cell));
    made(&stated)
}

/// The custom rule of `formula` over the cell in the constant that holds its
/// XML.
fn custom(formula: &str) -> DataValidation {
    let cell = match formula {
        "2" => "A2",
        "S!A1" => "A3",
        "S!A2" => "A4",
        _ => "A1",
    };
    custom_at(formula, cell)
}

/// The rules of `formula` over the cells `B10000`, `B10001`, … : every
/// element has the same length.
fn numbered(formula: &str, count: u32) -> impl Iterator<Item = DataValidation> + '_ {
    (10_000..10_000 + count).map(move |row| custom_at(formula, &format!("B{row}")))
}

/// The elements `numbered` writes: `element`, which is written over `cell`,
/// with `cell` replaced by each cell.
fn repeated(element: &str, cell: &str, count: u32) -> String {
    (10_000..10_000 + count)
        .map(|row| element.replace(cell, &format!("B{row}")))
        .collect()
}

/// The spools made and the length of each append to one of them.
#[derive(Default)]
struct Seen {
    spools: usize,
    appends: Vec<usize>,
}

/// A factory of spools in memory that records what is done with them.
#[derive(Clone, Default)]
struct Recording(Rc<RefCell<Seen>>);

struct Recorded(MemorySpool, Rc<RefCell<Seen>>);

impl Spool for Recorded {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.1.borrow_mut().appends.push(bytes.len());
        self.0.append(bytes)
    }

    fn read_exact_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.0.read_exact_at(offset, buf)
    }
}

impl SpoolFactory for Recording {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        self.0.borrow_mut().spools += 1;
        Ok(Box::new(Recorded(MemorySpool::default(), self.0.clone())))
    }
}

/// A factory that makes no spool.
struct NoSpools;

impl SpoolFactory for NoSpools {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        Err(io::Error::other("no space for a spool"))
    }
}

/// The rules `rules`, held in memory up to `spill_at` bytes.
fn collected(rules: &[DataValidation], spill_at: u64) -> DataValidations {
    let mut writer = DataValidationsWriter::with_spools(Box::new(MemorySpools), spill_at);
    for validation in rules {
        writer.push(validation).unwrap();
    }
    writer.finish()
}

/// What `write` and `write_extension` write.
fn both(validations: &mut DataValidations) -> (String, String) {
    let (mut plain, mut extension) = (Vec::new(), Vec::new());
    validations.write(&mut plain).unwrap();
    validations.write_extension(&mut extension).unwrap();
    (
        String::from_utf8(plain).unwrap(),
        String::from_utf8(extension).unwrap(),
    )
}

fn mixed() -> [DataValidation; 4] {
    [custom("S!A1"), custom("1"), custom("S!A2"), custom("2")]
}

fn expected() -> (String, String) {
    (
        format!(r#"<dataValidations count="2">{PLAIN_A}{PLAIN_B}</dataValidations>"#),
        format!(
            r#"{EXT_START}<x14:dataValidations count="2">{EXTENSION_A}{EXTENSION_B}</x14:dataValidations></ext>"#
        ),
    )
}

#[test]
fn each_form_is_a_list_of_its_rules_in_the_order_added_with_their_count() {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    for validation in &mixed() {
        writer.push(validation).unwrap();
    }
    assert_eq!(both(&mut writer.finish()), expected());
}

#[test]
fn a_form_with_no_rule_writes_nothing() {
    assert_eq!(both(&mut collected(&[], 0)), (String::new(), String::new()));
    let (plain, extension) = both(&mut collected(&[custom("1")], u64::MAX));
    assert_eq!(
        plain,
        format!(r#"<dataValidations count="1">{PLAIN_A}</dataValidations>"#)
    );
    assert_eq!(extension, "");
    let (plain, extension) = both(&mut collected(&[custom("S!A1")], u64::MAX));
    assert_eq!(plain, "");
    assert_eq!(
        extension,
        format!(
            r#"{EXT_START}<x14:dataValidations count="1">{EXTENSION_A}</x14:dataValidations></ext>"#
        )
    );
}

#[test]
fn rules_held_in_a_spool_are_written_as_rules_held_in_memory_each_time() {
    let mut spilled = collected(&mixed(), 0);
    assert_eq!(both(&mut spilled), expected());
    assert_eq!(both(&mut spilled), expected());
}

#[test]
fn each_form_is_spilled_when_its_own_bytes_pass_the_size_given() {
    let spools_after = |spill_at: usize, rules: &[DataValidation]| {
        let recording = Recording::default();
        let mut writer =
            DataValidationsWriter::with_spools(Box::new(recording.clone()), spill_at as u64);
        for validation in rules {
            writer.push(validation).unwrap();
        }
        recording.0.borrow().spools
    };
    let (plain, extension) = (PLAIN_A.len(), EXTENSION_A.len());
    assert_eq!(spools_after(plain, &[custom("1")]), 0);
    assert_eq!(spools_after(plain - 1, &[custom("1")]), 1);
    // The two forms together pass the size, each alone does not.
    let one_each = [custom("1"), custom("S!A1")];
    assert_eq!(spools_after(extension, &one_each), 0);
    let two_each = mixed();
    assert_eq!(spools_after(extension, &two_each), 2);
}

#[test]
fn a_spilled_form_keeps_at_most_8_kib_in_memory() {
    let recording = Recording::default();
    let mut writer = DataValidationsWriter::with_spools(Box::new(recording.clone()), 0);
    for validation in numbered("1", 300) {
        writer.push(&validation).unwrap();
    }
    // The bytes go to the spool in whole write buffers of whole rules.
    let length = PLAIN_A.len() + "B10000".len() - "A1".len();
    let per_buffer = 8_192 / length * length;
    let appends = recording.0.borrow().appends.clone();
    let full: Vec<usize> = appends.into_iter().filter(|&length| length > 0).collect();
    assert_eq!(full, vec![per_buffer; 300 * length / per_buffer]);
}

#[test]
fn a_spool_that_cannot_be_made_is_an_error_and_the_rule_is_not_added() {
    let mut spools = NoSpools;
    let mut writer = DataValidationsWriter::new(&mut spools, PLAIN_A.len() as u64);
    writer.push(&custom("1")).unwrap();
    let result = writer.push(&custom("2"));
    assert!(matches!(result, Err(WriteError::Spool(_))), "{result:?}");
    let (plain, _) = both(&mut writer.finish());
    assert_eq!(
        plain,
        format!(r#"<dataValidations count="1">{PLAIN_A}</dataValidations>"#)
    );
}

#[test]
fn a_spool_that_cannot_be_made_is_an_error_for_a_rule_of_the_extension_too() {
    let mut spools = NoSpools;
    let mut writer = DataValidationsWriter::new(&mut spools, EXTENSION_A.len() as u64);
    writer.push(&custom("S!A1")).unwrap();
    let result = writer.push(&custom("S!A2"));
    assert!(matches!(result, Err(WriteError::Spool(_))), "{result:?}");
    let (_, extension) = both(&mut writer.finish());
    assert_eq!(
        extension,
        format!(
            r#"{EXT_START}<x14:dataValidations count="1">{EXTENSION_A}</x14:dataValidations></ext>"#
        )
    );
}

#[test]
fn a_spool_that_cannot_be_read_is_a_spool_error() {
    let mut spools = Unreadables;
    let mut writer = DataValidationsWriter::new(&mut spools, 0);
    // More than the 8 KiB write buffer, so bytes reach the spool.
    for (plain, extension) in numbered("1", 200).zip(numbered("S!A1", 200)) {
        writer.push(&plain).unwrap();
        // The cells of `numbered` are in column B; these are in column C.
        let cell = extension.sqref().to_string().replace('B', "C");
        writer.push(&custom_at("S!A1", &cell)).unwrap();
    }
    let mut validations = writer.finish();
    let result = validations.write(&mut Vec::new());
    assert!(matches!(result, Err(WriteError::Spool(_))), "{result:?}");
    let result = validations.write_extension(&mut Vec::new());
    assert!(matches!(result, Err(WriteError::Spool(_))), "{result:?}");
}

#[test]
fn a_failure_of_the_output_at_any_byte_is_returned() {
    let mut validations = collected(&mixed(), u64::MAX);
    let (plain, extension) = expected();
    for fail_after in 0..plain.len() {
        let result = validations.write(&mut Sink::failing_after(fail_after));
        assert!(matches!(result, Err(WriteError::Io(_))), "{fail_after}");
    }
    for fail_after in 0..extension.len() {
        let result = validations.write_extension(&mut Sink::failing_after(fail_after));
        assert!(matches!(result, Err(WriteError::Io(_))), "{fail_after}");
    }
}

#[test]
fn a_sheet_holds_65534_rules_of_each_form_and_each_list_counts_its_own() {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    let mut extension = (10_000..).map(|row| custom_at("S!A1", &format!("C{row}")));
    for validation in extension.by_ref().take(65_533) {
        writer.push(&validation).unwrap();
    }
    for validation in numbered("1", 65_534) {
        writer.push(&validation).unwrap();
    }
    let result = writer.push(&custom("1"));
    assert!(
        matches!(
            result,
            Err(WriteError::TooManyDataValidations { limit: 65_534 })
        ),
        "{result:?}"
    );
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err("a sheet holds at most 65534 data validations in `dataValidations`, and as many in the x14 extension".to_owned())
    );
    writer.push(&extension.next().unwrap()).unwrap();
    let result = writer.push(&custom("S!A1"));
    assert!(
        matches!(result, Err(WriteError::TooManyDataValidations { .. })),
        "{result:?}"
    );
    let (plain_list, extension_list) = both(&mut writer.finish());
    // `assert!` rather than `assert_eq!`, which would print both megabytes.
    assert!(
        plain_list
            == format!(
                r#"<dataValidations count="65534">{}</dataValidations>"#,
                repeated(PLAIN_A, "A1", 65_534)
            )
    );
    let extension_items = repeated(EXTENSION_A, "A3", 65_534).replace(">B", ">C");
    assert!(
        extension_list
            == format!(
                r#"{EXT_START}<x14:dataValidations count="65534">{extension_items}</x14:dataValidations></ext>"#
            )
    );
}

/// The sheet error of a `push` that must fail.
fn refused(result: Result<(), WriteError>) -> SheetError {
    match result {
        Err(WriteError::Sheet(error)) => error,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_list_formula_that_names_a_sheet_is_added_to_the_extension() {
    let list = made(&rule(ValidationKind::List {
        source: ListSource::Formula("S!A1".to_owned()),
        dropdown: true,
    }));
    let (plain, extension) = both(&mut collected(&[list], u64::MAX));
    assert_eq!(plain, "");
    assert_eq!(
        extension,
        format!(
            "{EXT_START}<x14:dataValidations count=\"1\"><x14:dataValidation type=\"list\" showDropDown=\"1\"><x14:formula1><xm:f>S!A1</xm:f></x14:formula1><xm:sqref>A1</xm:sqref></x14:dataValidation></x14:dataValidations></ext>"
        )
    );
}

#[test]
fn a_rule_that_shares_a_cell_with_an_earlier_one_of_either_form_is_refused() {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    writer.push(&custom_at("1", "A1:B2")).unwrap();
    writer.push(&custom_at("S!A1", "D1:E2")).unwrap();
    for (formula, cells, other) in [
        ("1", "B2:C3", "A1:B2"),
        ("S!A1", "A1", "A1:B2"),
        ("1", "E1", "D1:E2"),
        ("S!A1", "D2:F9", "D1:E2"),
    ] {
        let error = refused(writer.push(&custom_at(formula, cells)));
        assert_eq!(
            error,
            SheetError::DataValidationOverlap {
                range: range(cells),
                other: range(other),
            },
            "{formula} {cells}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "the data validation of {} overlaps the one of {}",
                range(cells),
                range(other)
            )
        );
    }
    // Ranges of one rule may share cells, and a rule beside another shares no
    // cell with it.
    let mut stated = rule(ValidationKind::Custom("3".to_owned()));
    stated.sqref = Sqref::new(vec![range("H1:I2"), range("I2:J3")]).unwrap();
    writer.push(&made(&stated)).unwrap();
    writer.push(&custom_at("4", "C1")).unwrap();
    let (plain, extension) = both(&mut writer.finish());
    assert_eq!(
        plain,
        concat!(
            r#"<dataValidations count="3"><dataValidation type="custom" sqref="A1:B2"><formula1>1</formula1></dataValidation>"#,
            r#"<dataValidation type="custom" sqref="H1:I2 I2:J3"><formula1>3</formula1></dataValidation>"#,
            r#"<dataValidation type="custom" sqref="C1"><formula1>4</formula1></dataValidation></dataValidations>"#
        )
    );
    assert_eq!(
        extension,
        format!(
            r#"{EXT_START}<x14:dataValidations count="1"><x14:dataValidation type="custom"><x14:formula1><xm:f>S!A1</xm:f></x14:formula1><xm:sqref>D1:E2</xm:sqref></x14:dataValidation></x14:dataValidations></ext>"#
        )
    );
}

#[test]
fn a_rule_that_cannot_be_stored_is_not_compared_with_later_rules() {
    let mut spools = NoSpools;
    let mut writer = DataValidationsWriter::new(&mut spools, PLAIN_A.len() as u64);
    writer.push(&custom("1")).unwrap();
    assert!(matches!(
        writer.push(&custom("2")),
        Err(WriteError::Spool(_))
    ));
    // The second push of the same cells fails for the spool, not for overlap.
    assert!(matches!(
        writer.push(&custom("2")),
        Err(WriteError::Spool(_))
    ));
}

/// Adds 32 rules of `formula` of 8,192 cells each: the columns A to P of the
/// 16,384 rows from `first_row`.
fn fill(writer: &mut DataValidationsWriter<'_>, formula: &str, first_row: u32) {
    for number in 0..32_u32 {
        let cells = (number * 8_192..(number + 1) * 8_192)
            .map(|n| {
                let column = char::from(b'A' + u8::try_from(n % 16).unwrap());
                range(&format!("{column}{}", first_row + n / 16))
            })
            .collect();
        let mut stated = rule(ValidationKind::Custom(formula.to_owned()));
        stated.sqref = Sqref::new(cells).unwrap();
        writer.push(&made(&stated)).unwrap();
    }
}

#[test]
fn each_form_of_a_sheet_takes_262144_cell_ranges() {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    fill(&mut writer, "1", 1);
    let error = refused(writer.push(&custom_at("1", "AA1")));
    assert_eq!(error, SheetError::RuleRangesTooMany { limit: 262_144 });
    assert_eq!(
        error.to_string(),
        "a list of rules of the sheet can have at most 262144 cell ranges"
    );
    // The list of the extension has its own limit.
    fill(&mut writer, "S!A1", 16_385);
    let error = refused(writer.push(&custom_at("S!A1", "AA2")));
    assert_eq!(error, SheetError::RuleRangesTooMany { limit: 262_144 });
}
