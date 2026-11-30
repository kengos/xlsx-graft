//! [`SpillReader`]: reading a buffer whole in chunks before and after the
//! spill, seeking from the start, the end and the current position, a seek
//! that `std::io::Seek` forbids, and a spool that fails.

use super::FlakySpools;
use crate::{MemorySpools, SpillBuffer};
use std::io::{ErrorKind, Read, Seek, SeekFrom};

/// `len` bytes that differ from place to place.
fn bytes(len: usize) -> Vec<u8> {
    (0..len).map(|n| (n * 7 + n / 251) as u8).collect()
}

/// A buffer of `data`, spilled to a memory spool with a write buffer of 10
/// bytes when `spilled`, the second half appended after the spill.
fn filled(data: &[u8], spilled: bool) -> SpillBuffer {
    let mut buffer = SpillBuffer::new();
    buffer.append(&data[..data.len() / 2]).unwrap();
    if spilled {
        buffer.spill(&mut MemorySpools, 10).unwrap();
    }
    buffer.append(&data[data.len() / 2..]).unwrap();
    buffer
}

#[test]
fn it_reads_every_byte_in_chunks_before_and_after_the_spill() {
    let data = bytes(1_000);
    for spilled in [false, true] {
        let mut buffer = filled(&data, spilled);
        assert_eq!(buffer.is_spilled(), spilled);
        let mut reader = buffer.reader();
        let mut out = Vec::<u8>::new();
        let mut chunk = [0; 7];
        loop {
            let read = reader.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            out.extend(&chunk[..read]);
        }
        assert_eq!(out, data, "spilled: {spilled}");
        // Read again from a new reader, and with read_to_end.
        let mut again = Vec::new();
        buffer.reader().read_to_end(&mut again).unwrap();
        assert_eq!(again, data, "spilled: {spilled}");
    }
}

#[test]
fn it_seeks_from_the_start_the_end_and_the_current_position() {
    let data = bytes(100);
    let mut buffer = filled(&data, true);
    let mut reader = buffer.reader();
    let mut four = [0; 4];
    assert_eq!(reader.seek(SeekFrom::Start(10)).unwrap(), 10);
    reader.read_exact(&mut four).unwrap();
    assert_eq!(four, data[10..14]);
    assert_eq!(reader.seek(SeekFrom::Current(-4)).unwrap(), 10);
    assert_eq!(reader.seek(SeekFrom::Current(6)).unwrap(), 16);
    reader.read_exact(&mut four).unwrap();
    assert_eq!(four, data[16..20]);
    assert_eq!(reader.seek(SeekFrom::End(-4)).unwrap(), 96);
    reader.read_exact(&mut four).unwrap();
    assert_eq!(four, data[96..]);
    assert_eq!(reader.seek(SeekFrom::End(0)).unwrap(), 100);
    assert_eq!(reader.read(&mut four).unwrap(), 0);
    assert_eq!(reader.seek(SeekFrom::Start(0)).unwrap(), 0);
    reader.read_exact(&mut four).unwrap();
    assert_eq!(four, data[..4]);
    // `stream_position` is a seek of 0 from the current position.
    assert_eq!(reader.stream_position().unwrap(), 4);
}

#[test]
fn a_position_past_the_end_is_allowed_and_reads_nothing() {
    let mut buffer = filled(&bytes(10), false);
    let mut reader = buffer.reader();
    assert_eq!(reader.seek(SeekFrom::Start(50)).unwrap(), 50);
    assert_eq!(reader.read(&mut [0; 4]).unwrap(), 0);
    assert_eq!(reader.seek(SeekFrom::End(5)).unwrap(), 15);
    assert_eq!(reader.read(&mut [0; 4]).unwrap(), 0);
    assert_eq!(reader.seek(SeekFrom::Current(-15)).unwrap(), 0);
    assert_eq!(reader.read(&mut [0; 4]).unwrap(), 4);
}

#[test]
fn a_position_below_zero_or_past_u64_is_invalid_input() {
    let mut buffer = filled(&bytes(10), false);
    let mut reader = buffer.reader();
    let kind = |result: std::io::Result<u64>| result.unwrap_err().kind();
    assert_eq!(
        kind(reader.seek(SeekFrom::End(-11))),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        kind(reader.seek(SeekFrom::Current(-1))),
        ErrorKind::InvalidInput
    );
    // The failed seeks left the position at 0.
    assert_eq!(reader.stream_position().unwrap(), 0);
    reader.seek(SeekFrom::Start(u64::MAX)).unwrap();
    assert_eq!(
        kind(reader.seek(SeekFrom::Current(1))),
        ErrorKind::InvalidInput
    );
    assert_eq!(reader.stream_position().unwrap(), u64::MAX);
    // The end of a buffer of 10 bytes plus `i64::MAX` still fits in a u64.
    assert_eq!(
        reader.seek(SeekFrom::End(i64::MAX)).unwrap(),
        10 + i64::MAX as u64
    );
}

#[test]
fn a_spool_that_fails_to_read_is_an_io_error() {
    let mut spools = FlakySpools::default();
    let mut buffer = SpillBuffer::new();
    buffer.spill(&mut spools, 10).unwrap();
    buffer.append(&bytes(1_000)).unwrap();
    spools.budget.set(Some(0));
    let error = buffer.reader().read(&mut [0; 10]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Other);
    assert!(error.to_string().contains("the disk went away"));
}
