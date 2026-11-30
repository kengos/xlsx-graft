//! [`write_bytes_checked`]: below and above the size where the output is
//! spilled to a spool, what each verdict does to the bytes already in `out`, and
//! the failures of the write, the check and the spool.

use crate::{Verdict, WriteError, write_bytes_checked};
use std::cell::Cell;
use std::io::{self, Read, Write};
use std::rc::Rc;
use xlsx_graft_spool::SpillReader;
use xlsx_graft_spool::{MemorySpool, MemorySpools, Spool, SpoolFactory};

/// A memory spool that counts its appends.
struct CountingSpool(MemorySpool, Rc<Cell<usize>>);

impl Spool for CountingSpool {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.1.set(self.1.get() + 1);
        self.0.append(bytes)
    }

    fn read_exact_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.0.read_exact_at(offset, buf)
    }
}

/// Makes memory spools, counting them and their appends.
#[derive(Default)]
struct Counting {
    created: usize,
    appends: Rc<Cell<usize>>,
}

impl SpoolFactory for Counting {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        self.created += 1;
        Ok(Box::new(CountingSpool(
            MemorySpool::new(),
            Rc::clone(&self.appends),
        )))
    }
}

/// Makes spools that cannot be made.
struct Refusing;

impl SpoolFactory for Refusing {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        Err(io::Error::other("no room for a spool"))
    }
}

/// A spool that appends but cannot be read.
struct Unreadable(MemorySpool);

impl Spool for Unreadable {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.0.append(bytes)
    }

    fn read_exact_at(&mut self, _: u64, _: &mut [u8]) -> io::Result<()> {
        Err(io::Error::other("the disk went away"))
    }
}

/// A spool that cannot append what it is given, apart from nothing.
struct Full;

impl Spool for Full {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        Err(io::Error::other("the disk is full"))
    }

    fn read_exact_at(&mut self, _: u64, _: &mut [u8]) -> io::Result<()> {
        Ok(())
    }
}

struct FullSpools;

impl SpoolFactory for FullSpools {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        Ok(Box::new(Full))
    }
}

struct UnreadableSpools;

impl SpoolFactory for UnreadableSpools {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        Ok(Box::new(Unreadable(MemorySpool::new())))
    }
}

/// The error type of a caller of the function, which `WriteError` converts
/// into.
#[derive(Debug, PartialEq, Eq)]
enum Mine {
    Write(String),
    Check,
}

impl From<WriteError> for Mine {
    fn from(error: WriteError) -> Self {
        Self::Write(error.to_string())
    }
}

/// Bytes that differ from place to place.
fn bytes(len: usize) -> Vec<u8> {
    (0..len).map(|n| (n * 7 + n / 251) as u8).collect()
}

type Written = Box<dyn FnOnce(&mut dyn Write) -> Result<Option<u64>, WriteError>>;
type Checked = Box<dyn FnOnce(u64, &mut SpillReader<'_>) -> Result<Verdict<Vec<u8>>, Mine>>;

/// Calls `write_bytes_checked` with the one set of types every test uses:
/// the coverage gate counts a line of a generic function as covered only
/// when one instantiation covers it, and each closure has a type of its own.
fn run(
    spools: &mut dyn SpoolFactory,
    spill_bytes: u64,
    out: &mut Vec<u8>,
    write: Written,
    check: Checked,
) -> Result<Option<Verdict<Vec<u8>>>, Mine> {
    write_bytes_checked(spools, spill_bytes, out, write, check)
}

/// A check that reads all it is given, and keeps it.
fn keep_all() -> Checked {
    Box::new(|len, reader| {
        let mut seen = Vec::new();
        reader.read_to_end(&mut seen).unwrap();
        assert_eq!(seen.len() as u64, len);
        Ok(Verdict::Keep(seen))
    })
}

/// Writes `data` in chunks of 1,000 bytes.
fn write_chunks(data: Vec<u8>) -> Written {
    Box::new(move |out| {
        for chunk in data.chunks(1_000) {
            out.write_all(chunk)?;
        }
        out.flush()?;
        Ok(Some(data.len() as u64))
    })
}

#[test]
fn bytes_that_fit_stay_in_memory_and_a_keep_appends_them_to_out() {
    let mut spools = Counting::default();
    let mut out = b"before:".to_vec();
    // At the limit exactly, not past it.
    let verdict = run(
        &mut spools,
        8,
        &mut out,
        write_chunks(b"12345678".to_vec()),
        keep_all(),
    );
    assert_eq!(verdict.unwrap(), Some(Verdict::Keep(b"12345678".to_vec())));
    assert_eq!(out, b"before:12345678");
    assert_eq!(spools.created, 0);
}

#[test]
fn bytes_past_the_limit_are_spilled_to_a_spool_and_a_keep_appends_them_to_out() {
    let data = bytes(200_000);
    for (limit, created) in [(8, 1), (199_999, 1), (200_000, 0)] {
        let mut spools = Counting::default();
        let mut out = b"before:".to_vec();
        let verdict = run(
            &mut spools,
            limit,
            &mut out,
            write_chunks(data.clone()),
            keep_all(),
        );
        assert_eq!(
            verdict.unwrap(),
            Some(Verdict::Keep(data.clone())),
            "{limit}"
        );
        assert_eq!(&out[..7], b"before:");
        assert_eq!(out[7..], data, "{limit}");
        assert_eq!(spools.created, created, "{limit}");
    }
}

#[test]
fn a_spooled_output_is_held_in_a_write_buffer_of_64_kib() {
    let mut spools = Counting::default();
    let mut out = Vec::new();
    let verdict = run(
        &mut spools,
        8,
        &mut out,
        write_chunks(bytes(200_000)),
        keep_all(),
    );
    assert!(verdict.is_ok());
    // One append of the (empty) bytes at the spill, then one each time the
    // 64 KiB write buffer fills: 200,000 / 65,536 = 3 times, not once per
    // chunk of 1,000 bytes.
    assert_eq!(spools.appends.get(), 1 + 200_000 / (64 * 1024));
}

#[test]
fn a_check_reads_from_the_first_byte_and_can_seek() {
    use std::io::{Seek, SeekFrom};
    let data = bytes(5_000);
    let mut out = Vec::new();
    let check: Checked = Box::new(|_, r| {
        let mut tail = [0; 10];
        r.seek(SeekFrom::End(-10)).unwrap();
        r.read_exact(&mut tail).unwrap();
        r.seek(SeekFrom::Start(0)).unwrap();
        let mut head = [0; 10];
        r.read_exact(&mut head).unwrap();
        Ok(Verdict::Keep([head, tail].concat()))
    });
    let verdict = run(
        &mut MemorySpools,
        100,
        &mut out,
        write_chunks(data.clone()),
        check,
    );
    let seen = verdict.unwrap().unwrap().into_inner();
    assert_eq!(seen[..10], data[..10]);
    assert_eq!(seen[10..], data[4_990..]);
}

#[test]
fn a_discard_leaves_out_as_it_was_and_gives_the_value() {
    for limit in [8, 1 << 20] {
        let mut out = b"before".to_vec();
        let check: Checked = Box::new(|len, _| Ok(Verdict::Discard(len.to_le_bytes().to_vec())));
        let verdict = run(
            &mut MemorySpools,
            limit,
            &mut out,
            write_chunks(bytes(100)),
            check,
        );
        assert_eq!(
            verdict.unwrap(),
            Some(Verdict::Discard(100u64.to_le_bytes().to_vec()))
        );
        assert_eq!(out, b"before");
    }
}

#[test]
fn an_error_of_the_check_is_returned_and_out_is_as_it_was() {
    let mut out = b"before".to_vec();
    let check: Checked = Box::new(|_, _| Err(Mine::Check));
    let result = run(
        &mut MemorySpools,
        8,
        &mut out,
        write_chunks(bytes(100)),
        check,
    );
    assert_eq!(result, Err(Mine::Check));
    assert_eq!(out, b"before");
}

#[test]
fn a_write_that_gives_nothing_gives_nothing_and_the_check_is_not_called() {
    let called = Rc::new(Cell::new(false));
    let seen = Rc::clone(&called);
    let mut out = b"before".to_vec();
    let write: Written = Box::new(|out| {
        out.write_all(b"partial bytes past the limit")?;
        Ok(None)
    });
    let check: Checked = Box::new(move |_, _| {
        seen.set(true);
        Ok(Verdict::Keep(Vec::new()))
    });
    let result = run(&mut MemorySpools, 8, &mut out, write, check);
    assert_eq!(result, Ok(None));
    assert!(!called.get());
    assert_eq!(out, b"before");
}

#[test]
fn an_error_of_the_write_is_converted_and_the_check_is_not_called() {
    let called = Rc::new(Cell::new(false));
    let seen = Rc::clone(&called);
    let mut out = Vec::new();
    let check: Checked = Box::new(move |_, _| {
        seen.set(true);
        Ok(Verdict::Keep(Vec::new()))
    });
    let write: Written = Box::new(|_| Err(WriteError::Unusable));
    let result = run(&mut MemorySpools, 8, &mut out, write, check);
    let Err(Mine::Write(message)) = result else {
        panic!("{result:?}");
    };
    assert!(message.contains("an earlier call failed"), "{message}");
    assert!(!called.get());
    assert!(out.is_empty());
}

#[test]
fn a_spool_that_cannot_be_made_fails_the_write_as_an_io_error() {
    let mut out = Vec::new();
    let result = run(
        &mut Refusing,
        8,
        &mut out,
        write_chunks(bytes(100)),
        keep_all(),
    );
    let Err(Mine::Write(message)) = result else {
        panic!("{result:?}");
    };
    assert!(message.contains("no room for a spool"), "{message}");
    assert!(out.is_empty());
}

#[test]
fn a_spool_that_cannot_be_appended_to_fails_the_write_as_an_io_error() {
    let mut out = Vec::new();
    // The write buffer of 64 KiB fills and goes to the spool.
    let result = run(
        &mut FullSpools,
        8,
        &mut out,
        write_chunks(bytes(200_000)),
        keep_all(),
    );
    let Err(Mine::Write(message)) = result else {
        panic!("{result:?}");
    };
    assert!(message.contains("the disk is full"), "{message}");
    assert!(out.is_empty());
}

#[test]
fn a_spool_that_fails_to_read_after_a_keep_fails_the_copy_and_out_is_as_it_was() {
    let mut out = b"before".to_vec();
    let check: Checked = Box::new(|_, _| Ok(Verdict::Keep(Vec::new())));
    let result = run(
        &mut UnreadableSpools,
        8,
        &mut out,
        write_chunks(bytes(200_000)),
        check,
    );
    let Err(Mine::Write(message)) = result else {
        panic!("{result:?}");
    };
    assert!(message.contains("the disk went away"), "{message}");
    assert_eq!(out, b"before");
}

#[test]
fn a_verdict_gives_its_value_whichever_it_is() {
    assert_eq!(Verdict::Keep(1).into_inner(), 1);
    assert_eq!(Verdict::Discard(2).into_inner(), 2);
}
