//! [`SharedSpools`]: the scratch storage of the lists of data validations of
//! a session. Every spool it makes appends its bytes to one spool of the
//! session's [`Spools`], so a workbook written to a file opens one temporary
//! file for all the lists, however many sheets have rules.

use super::Spools;
use std::cell::{OnceCell, RefCell};
use std::io;
use std::rc::Rc;
use xlsx_graft_spool::{Spool, SpoolFactory};

/// A handle: a clone makes spools that append to the same spool.
#[derive(Clone)]
pub(in crate::write) struct SharedSpools<'s> {
    spools: Spools<'s>,
    /// Made when the first spool is made.
    under: Rc<OnceCell<Rc<RefCell<Under>>>>,
}

/// The spool every [`Part`] appends to.
struct Under {
    spool: Box<dyn Spool>,
    /// How many bytes were appended to `spool`.
    end: u64,
}

/// Bytes of a [`Part`] that are next to each other in the spool under it.
struct Extent {
    /// Where they start in the part.
    start: u64,
    /// Where they start in the spool under it.
    at: u64,
    len: u64,
}

/// A spool made by [`SharedSpools`].
struct Part {
    under: Rc<RefCell<Under>>,
    /// The bytes of the part, in the order appended.
    extents: Vec<Extent>,
    len: u64,
}

impl<'s> SharedSpools<'s> {
    /// Spools that all append to one spool of `spools`.
    pub(in crate::write) fn new(spools: Spools<'s>) -> Self {
        Self {
            spools,
            under: Rc::default(),
        }
    }
}

impl SpoolFactory for SharedSpools<'_> {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        let under = match self.under.get() {
            Some(under) => under,
            None => {
                let spool = self.spools.create()?;
                let under = Under { spool, end: 0 };
                self.under.get_or_init(|| Rc::new(RefCell::new(under)))
            }
        };
        Ok(Box::new(Part {
            under: Rc::clone(under),
            extents: Vec::new(),
            len: 0,
        }))
    }
}

impl Spool for Part {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let mut under = self.under.borrow_mut();
        under.spool.append(bytes)?;
        let (at, len) = (under.end, bytes.len() as u64);
        under.end = at.saturating_add(len);
        match self.extents.last_mut() {
            Some(extent) if extent.at.saturating_add(extent.len) == at => {
                extent.len = extent.len.saturating_add(len);
            }
            _ => self.extents.push(Extent {
                start: self.len,
                at,
                len,
            }),
        }
        self.len = self.len.saturating_add(len);
        Ok(())
    }

    fn read_exact_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let stop = offset.checked_add(buf.len() as u64);
        if stop.is_none_or(|stop| stop > self.len) {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the range runs past the end of the spool",
            ));
        }
        let mut under = self.under.borrow_mut();
        // The first extent that ends after `offset`.
        let first = self
            .extents
            .partition_point(|extent| extent.start.saturating_add(extent.len) <= offset);
        let mut offset = offset;
        let mut rest = buf;
        for extent in self.extents.iter().skip(first) {
            if rest.is_empty() {
                break;
            }
            let skipped = offset.saturating_sub(extent.start);
            let left = extent.len.saturating_sub(skipped);
            let most = usize::try_from(left).map_or(rest.len(), |left| left.min(rest.len()));
            let (head, tail) = rest.split_at_mut(most);
            under
                .spool
                .read_exact_at(extent.at.saturating_add(skipped), head)?;
            rest = tail;
            offset = offset.saturating_add(most as u64);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
