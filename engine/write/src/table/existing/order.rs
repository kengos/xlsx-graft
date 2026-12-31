//! [`ExistingTable::column_order`]: where the header row of a sheet puts each
//! column of its table. The names in the table part are compared one at a time as
//! the part is read, and none is held.

use super::{ExistingTable, scan};
use crate::WriteError;
use std::collections::HashMap;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, Location};
use xlsx_graft_package::{Package, Presence};
use xlsx_graft_xml::XmlLimits;

/// What a header row says of the columns of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderOrder {
    /// It holds the name of each column once: for each cell, from the left, the
    /// position the column of that name has in the part, from 0. This is the
    /// `order` of [`TableChange::Replace`](crate::table::TableChange::Replace).
    Order(Vec<usize>),
    /// It is not each name of the columns once, or the table is not
    /// [`reorderable`](ExistingTable::reorderable).
    NotTheNames,
}

impl ExistingTable {
    /// The order that `header`, the texts of the cells of the header row from the
    /// left (`None` for a cell that is no string), puts the columns in. The names
    /// are compared as they are, letter case included, with their `_xHHHH_`
    /// escapes undone. Reads the part in `package`, the one the table was read
    /// from, again.
    ///
    /// `None` when the part cannot be read, with its diagnostic in `diagnostics`.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartMissing`] when `package` has no such part, and
    /// [`WriteError::Io`] when reading the package fails.
    pub fn column_order<R: Read + Seek>(
        &self,
        package: &mut Package<R>,
        header: &[Option<String>],
        limits: &XmlLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Option<HeaderOrder>, WriteError> {
        let Presence::Part(index) = package.find(&self.part) else {
            return Err(WriteError::PartMissing {
                name: self.part.to_string(),
            });
        };
        let Some(mut matching) = Matching::new(header) else {
            return Ok(Some(HeaderOrder::NotTheNames));
        };
        let Some(bytes) = package.read_xml_part(index, limits.max_bytes, diagnostics)? else {
            return Ok(None);
        };
        match scan(&self.part, &bytes, limits, |name| matching.take(name)) {
            Ok(table) => {
                let order = table
                    .filter(|table| table.reorderable)
                    .and_then(|_| matching.finish());
                Ok(Some(
                    order.map_or(HeaderOrder::NotTheNames, HeaderOrder::Order),
                ))
            }
            Err(diagnostic) => {
                let location = Location::default().with_part(self.part.as_str());
                diagnostics.push(diagnostic, location);
                Ok(None)
            }
        }
    }
}

/// The texts of a header row while the names of the columns are read.
struct Matching<'h> {
    /// The texts no name was equal to yet, each with its position.
    waiting: HashMap<&'h str, usize>,
    /// For each text, the position of the name equal to it.
    order: Vec<usize>,
    /// How many names were read.
    names: usize,
}

impl<'h> Matching<'h> {
    /// `None` when a cell of `header` is no string or two are the same.
    fn new(header: &'h [Option<String>]) -> Option<Self> {
        let texts = header.iter().zip(0..);
        let waiting: Option<HashMap<&str, usize>> = texts
            .map(|(text, position)| Some((text.as_deref()?, position)))
            .collect();
        let waiting = waiting.filter(|waiting| waiting.len() == header.len())?;
        Some(Self {
            waiting,
            order: vec![0; header.len()],
            names: 0,
        })
    }

    /// The next name of the part, from the left.
    fn take(&mut self, name: &str) {
        let place = (self.waiting.remove(name)).and_then(|at| self.order.get_mut(at));
        if let Some(place) = place {
            *place = self.names;
        }
        self.names += 1;
    }

    /// The order, when each text was equal to one name and no name was left over.
    fn finish(self) -> Option<Vec<usize>> {
        let whole = self.waiting.is_empty() && self.names == self.order.len();
        whole.then_some(self.order)
    }
}

#[cfg(test)]
mod tests;
