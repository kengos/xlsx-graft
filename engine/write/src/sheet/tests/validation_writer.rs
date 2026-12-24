//! `DataValidationsWriter` and `DataValidations`: the two lists written, the
//! order and the count of each, what is held in memory or in a spool, and the
//! failures.

use super::validation_elements::{made, rule};
use crate::WriteError;
use crate::sheet::{
    DataValidation, DataValidations, DataValidationsWriter, ListSource, ValidationKind,
};
use crate::tests::{Sink, Unreadables};
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use xlsx_graft_spool::{MemorySpool, MemorySpools, Spool, SpoolFactory};

const PLAIN_A: &str =
    r#"<dataValidation type="custom" sqref="A1"><formula1>1</formula1></dataValidation>"#;
const PLAIN_B: &str =
    r#"<dataValidation type="custom" sqref="A1"><formula1>2</formula1></dataValidation>"#;
const EXTENSION_A: &str = r#"<x14:dataValidation type="custom"><x14:formula1><xm:f>S!A1</xm:f></x14:formula1><xm:sqref>A1</xm:sqref></x14:dataValidation>"#;
const EXTENSION_B: &str = r#"<x14:dataValidation type="custom"><x14:formula1><xm:f>S!A2</xm:f></x14:formula1><xm:sqref>A1</xm:sqref></x14:dataValidation>"#;

const EXT_START: &str = r#"<ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">"#;

fn custom(formula: &str) -> DataValidation {
    made(&rule(ValidationKind::Custom(formula.to_owned())))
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
    let validation = custom("1");
    for _ in 0..300 {
        writer.push(&validation).unwrap();
    }
    // The bytes go to the spool in whole write buffers of whole rules.
    let per_buffer = 8_192 / PLAIN_A.len() * PLAIN_A.len();
    let appends = recording.0.borrow().appends.clone();
    let full: Vec<usize> = appends.into_iter().filter(|&length| length > 0).collect();
    assert_eq!(full, vec![per_buffer; 300 * PLAIN_A.len() / per_buffer]);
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
    for _ in 0..200 {
        writer.push(&custom("1")).unwrap();
        writer.push(&custom("S!A1")).unwrap();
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
fn a_sheet_holds_65534_rules_of_each_form() {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    let plain = custom("1");
    for _ in 0..65_534 {
        writer.push(&plain).unwrap();
    }
    let result = writer.push(&plain);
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
    let extension = custom("S!A1");
    for _ in 0..65_534 {
        writer.push(&extension).unwrap();
    }
    let result = writer.push(&extension);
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
                PLAIN_A.repeat(65_534)
            )
    );
    assert!(
        extension_list
            == format!(
                r#"{EXT_START}<x14:dataValidations count="65534">{}</x14:dataValidations></ext>"#,
                EXTENSION_A.repeat(65_534)
            )
    );
}

#[test]
fn the_rules_of_the_extension_are_not_counted_in_the_list_of_the_sheet() {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    let extension = custom("S!A1");
    for _ in 0..65_534 {
        writer.push(&extension).unwrap();
    }
    writer.push(&custom("1")).unwrap();
    let (plain, _) = both(&mut writer.finish());
    assert_eq!(
        plain,
        format!(r#"<dataValidations count="1">{PLAIN_A}</dataValidations>"#)
    );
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
