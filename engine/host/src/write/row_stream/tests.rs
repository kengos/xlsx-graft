//! `Maker`: from which byte the writer of a sheet's rows spills the deflated
//! rows, for a workbook written to a file and for one written to memory, and
//! from which byte a list of data validations spills.

use super::{Maker, Stream};
use crate::write::session::Sink;
use crate::write::spools::split;
use crate::write::spools::{SharedSpools, Spools};
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::{Row, RowCell, WriteError};

/// A `Maker` over `spools`, with the lists of rules of its own in them.
fn maker_of(spools: Spools<'_>, limit: u64) -> Maker<'_> {
    let rules = SharedSpools::new(spools.clone());
    Maker::new(spools, rules, limit, DateSystem::Base1900)
}

#[test]
fn rows_written_to_a_file_spill_from_the_first_byte_and_rows_written_to_memory_at_the_limit() {
    let (files, _) = split(Sink::Path(std::path::Path::new("out.xlsx")));
    let maker = maker_of(files, 1 << 20);
    assert_eq!(maker.spill_at, 0);
    let mut factory = MemorySpools;
    let (memory, _) = split(Sink::Bytes(&mut factory));
    let maker = maker_of(memory, 1 << 20);
    assert_eq!(maker.spill_at, 1 << 20);
}

#[test]
fn a_list_of_rules_written_to_a_file_spills_at_8_kib_or_at_the_limit_when_it_is_lower() {
    for (limit, expected) in [(1 << 20, 8_192), (8_192, 8_192), (100, 100)] {
        let (files, _) = split(Sink::Path(std::path::Path::new("out.xlsx")));
        let maker = maker_of(files, limit);
        assert_eq!(maker.rule_spill_at(), expected, "{limit}");
    }
}

#[test]
fn a_list_of_rules_written_to_memory_spills_at_the_limit() {
    for limit in [100, 1 << 20] {
        let mut factory = MemorySpools;
        let (memory, _) = split(Sink::Bytes(&mut factory));
        let maker = maker_of(memory, limit);
        assert_eq!(maker.rule_spill_at(), limit);
    }
}

fn stream(after: u32) -> Stream<'static> {
    let maker = maker_of(Spools::Files, 1 << 20);
    Stream::new(maker.writer(), after)
}

#[test]
fn a_row_that_is_not_after_the_last_row_given_or_the_row_the_stream_was_made_with_is_out_of_order()
{
    let mut stream = stream(5);
    for number in [4, 5] {
        let error = stream.push(&Row::new(number, &[])).unwrap_err();
        let expected = WriteError::RowOutOfOrder {
            row: number,
            last: 5,
        };
        assert_eq!(error.to_string(), expected.to_string());
        assert_eq!(stream.last_row(), 5);
    }
    stream.push(&Row::new(6, &[])).unwrap();
    assert_eq!(stream.last_row(), 6);
    let error = stream.push(&Row::new(6, &[])).unwrap_err();
    let expected = WriteError::RowOutOfOrder { row: 6, last: 6 };
    assert_eq!(error.to_string(), expected.to_string());
}

#[test]
fn follow_raises_the_last_row_given_to_a_later_row_of_the_sheet_and_never_lowers_it() {
    let mut stream = stream(3);
    stream.follow(2);
    assert_eq!(stream.last_row(), 3);
    stream.follow(20);
    assert_eq!(stream.last_row(), 20);
    // Row 21 has neither a cell nor a height, so it is given but not
    // written, and the ops of the sheet may still write to a later row:
    // `follow` raises the last row given from 21 to 30, and a lower row (25)
    // does not lower it.
    stream.push(&Row::new(21, &[])).unwrap();
    stream.follow(30);
    assert_eq!(stream.last_row(), 30);
    stream.follow(25);
    assert_eq!(stream.last_row(), 30);
}

#[test]
fn the_first_row_is_the_first_row_pushed_that_has_a_cell_or_a_height() {
    let mut stream = stream(0);
    let cell = [RowCell::new(1, None, CellValue::Integer(1))];
    stream.push(&Row::new(1, &[])).unwrap();
    assert_eq!(stream.first_row(), None);
    let mut tall = Row::new(2, &[]);
    tall.height = Some(20.0);
    stream.push(&tall).unwrap();
    assert_eq!(stream.first_row(), Some(2));
    stream.push(&Row::new(3, &cell)).unwrap();
    assert_eq!(stream.first_row(), Some(2));
    let mut other = self::stream(0);
    other.push(&Row::new(4, &cell)).unwrap();
    assert_eq!(other.first_row(), Some(4));
}
