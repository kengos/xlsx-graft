//! `SharedSpools`: what every `Spool` does (append, read any range back,
//! refuse a range past the end), for several spools that append to one spool
//! in turn, and the failures of that one spool.

use super::SharedSpools;
use crate::write::session::Sink;
use crate::write::spools::split;
use std::cell::{Cell, RefCell};
use std::io;
use std::rc::Rc;
use xlsx_graft_spool::{MemorySpool, Spool, SpoolFactory};

/// What the spool under the shared ones was asked to do.
#[derive(Default)]
struct Seen {
    made: Cell<usize>,
    /// The length of each read.
    reads: RefCell<Vec<usize>>,
    failing: Cell<bool>,
}

struct Watched(Rc<Seen>);

struct WatchedSpool {
    inner: MemorySpool,
    seen: Rc<Seen>,
}

fn failure(seen: &Seen) -> io::Result<()> {
    if seen.failing.get() {
        return Err(io::Error::other("the disk went away"));
    }
    Ok(())
}

impl Spool for WatchedSpool {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        failure(&self.seen)?;
        self.inner.append(bytes)
    }

    fn read_exact_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        failure(&self.seen)?;
        self.seen.reads.borrow_mut().push(buf.len());
        self.inner.read_exact_at(offset, buf)
    }
}

impl SpoolFactory for Watched {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        failure(&self.0)?;
        self.0.made.set(self.0.made.get() + 1);
        Ok(Box::new(WatchedSpool {
            inner: MemorySpool::new(),
            seen: Rc::clone(&self.0),
        }))
    }
}

/// Runs `test` with shared spools over a watched factory.
fn with_shared(test: impl FnOnce(&mut SharedSpools<'_>, &Seen)) {
    let seen = Rc::new(Seen::default());
    let mut factory = Watched(Rc::clone(&seen));
    let (spools, _) = split(Sink::Bytes(&mut factory));
    test(&mut SharedSpools::new(spools), &seen);
}

fn read(spool: &mut dyn Spool, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    let mut buf = vec![0; len];
    spool.read_exact_at(offset, &mut buf)?;
    Ok(buf)
}

/// Every range of `expected`, and every range one past its end, read back
/// from `spool`.
fn check_every_range(spool: &mut dyn Spool, expected: &[u8]) {
    for offset in 0..=expected.len() {
        for len in 0..=expected.len() - offset {
            let got = read(spool, offset as u64, len).unwrap();
            assert_eq!(got, &expected[offset..offset + len], "{offset}+{len}");
        }
        let past = expected.len() - offset + 1;
        let error = read(spool, offset as u64, past).unwrap_err();
        assert_eq!(
            error.kind(),
            io::ErrorKind::UnexpectedEof,
            "{offset}+{past}"
        );
    }
}

#[test]
fn every_range_of_each_spool_reads_back_between_appends_to_the_others() {
    with_shared(|shared, seen| {
        let mut spools = [shared.create().unwrap(), shared.clone().create().unwrap()];
        let mut expected = [Vec::new(), Vec::new()];
        let appends: [(usize, &[u8]); 8] = [
            (0, b"abc"),
            (1, b"de"),
            (1, b"f"),
            (0, b""),
            (0, b"g"),
            (1, b"hij"),
            (0, b"kl"),
            (0, b"m"),
        ];
        for (index, bytes) in appends {
            spools[index].append(bytes).unwrap();
            expected[index].extend_from_slice(bytes);
            for (spool, expected) in spools.iter_mut().zip(&expected) {
                check_every_range(&mut **spool, expected);
            }
        }
        assert_eq!(seen.made.get(), 1);
    });
}

#[test]
fn bytes_appended_next_to_each_other_in_the_spool_under_are_read_at_once() {
    with_shared(|shared, seen| {
        let mut first = shared.create().unwrap();
        let mut second = shared.create().unwrap();
        first.append(b"ab").unwrap();
        first.append(b"cd").unwrap();
        second.append(b"xy").unwrap();
        first.append(b"ef").unwrap();
        assert_eq!(read(&mut *first, 0, 6).unwrap(), b"abcdef");
        assert_eq!(*seen.reads.borrow(), [4, 2]);
        seen.reads.borrow_mut().clear();
        // A read from where the first extent ends starts at the second.
        assert_eq!(read(&mut *first, 4, 2).unwrap(), b"ef");
        assert_eq!(*seen.reads.borrow(), [2]);
    });
}

#[test]
fn an_empty_spool_reads_nothing_but_an_empty_range_at_zero() {
    with_shared(|shared, _| {
        let mut spool = shared.create().unwrap();
        assert_eq!(read(&mut *spool, 0, 0).unwrap(), b"");
        for (offset, len) in [(0, 1), (1, 0), (u64::MAX, 0), (u64::MAX, 2)] {
            let error = read(&mut *spool, offset, len).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof, "{offset}+{len}");
        }
    });
}

#[test]
fn a_failed_append_is_not_counted_and_a_failure_of_the_spool_under_is_returned() {
    with_shared(|shared, seen| {
        seen.failing.set(true);
        assert!(shared.create().is_err());
        seen.failing.set(false);
        let mut first = shared.create().unwrap();
        let mut second = shared.create().unwrap();
        first.append(b"ab").unwrap();
        seen.failing.set(true);
        assert!(first.append(b"cd").is_err());
        let error = read(&mut *first, 0, 2).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Other);
        seen.failing.set(false);
        second.append(b"ef").unwrap();
        first.append(b"gh").unwrap();
        check_every_range(&mut *first, b"abgh");
        check_every_range(&mut *second, b"ef");
    });
}
