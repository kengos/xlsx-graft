//! [`Baseline`] and [`Compared`]: the diagnostics of a workbook that was
//! written, split into those the write introduced and those it carried over
//! from the input.

use std::collections::HashMap;
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Location, Record};

/// The diagnostics of an input workbook, kept to tell which of the
/// diagnostics of the workbook written from it the write introduced.
///
/// Build one from the diagnostics [`verify`](crate::verify) pushed for the
/// input ([`from_diagnostics`](Self::from_diagnostics)), then
/// [`compare`](Self::compare) it with those pushed for the output.
///
/// Two findings are the same when their code, arguments and location (zip
/// entry, part, relationship id, relationships part, place and defined name)
/// are all equal; the line of the engine's source that pushed each (the
/// origin) is not compared. Findings are counted as a multiset: with one in
/// the input and two in the output, one is carried and one is introduced. A
/// change of any field of the location, or of any argument (a function's
/// `count`, for one), makes the output's finding unequal to the input's, so
/// it is introduced.
///
/// A diagnostic dropped past the collector's limit cannot be compared. The
/// number of errors and of warnings dropped from the input
/// ([`dropped_errors`](Self::dropped_errors),
/// [`dropped_warnings`](Self::dropped_warnings)) and from the output
/// ([`Compared::dropped_errors`], [`Compared::dropped_warnings`]) is
/// reported, and the caller judges them against its own `failOn`.
///
/// The baseline keeps how many errors and warnings the input's collector
/// dropped; it keeps no count of dropped notices. When that collector
/// dropped any diagnostic past its limit (a notice too), a finding the input
/// had may be among them, so the same finding in the output is not found in
/// the baseline and is introduced: `introduced` may then hold findings the
/// input also had.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Baseline {
    /// How many times each finding is in the input, by diagnostic and then
    /// location. [`compare`](Self::compare) looks a record up by references
    /// to its diagnostic and its location, so it builds no tuple key (and
    /// clones neither) for each record.
    counts: HashMap<Diagnostic, HashMap<Location, u64>>,
    dropped_errors: u64,
    dropped_warnings: u64,
}

/// The diagnostics of an output workbook, split by [`Baseline::compare`].
///
/// Both lists are in the order of the output's records. The output's
/// `diagnostics_truncated` notice is never in the baseline, so it is always
/// in `introduced`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    /// The findings of the output that the input did not have, or had fewer
    /// times.
    pub introduced: Vec<Record>,
    /// The findings of the output that the input had too.
    pub carried: Vec<Record>,
    /// How many errors the output's collector dropped past its limit.
    /// Those cannot be compared, so the caller judges this against its own
    /// `failOn`.
    pub dropped_errors: u64,
    /// How many warnings the output's collector dropped past its limit.
    /// Those cannot be compared, so the caller judges this against its own
    /// `failOn`.
    pub dropped_warnings: u64,
}

impl Baseline {
    /// A baseline of an input that had no findings: every finding of an
    /// output is introduced.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// A baseline of the findings in `found.records()`, and of the number of
    /// errors and warnings `found` dropped. The `diagnostics_truncated`
    /// notice is not in `records()` (`Diagnostics::finish` adds it), so it is
    /// not in the baseline.
    #[must_use]
    pub fn from_diagnostics(found: &Diagnostics) -> Self {
        let mut counts: HashMap<Diagnostic, HashMap<Location, u64>> = HashMap::new();
        for record in found.records() {
            let at = counts.entry(record.diagnostic.clone()).or_default();
            *at.entry(record.location.clone()).or_default() += 1;
        }
        Self {
            counts,
            dropped_errors: found.dropped_errors(),
            dropped_warnings: found.dropped_warnings(),
        }
    }

    /// How many errors the input's collector dropped past its limit.
    #[must_use]
    pub fn dropped_errors(&self) -> u64 {
        self.dropped_errors
    }

    /// How many warnings the input's collector dropped past its limit.
    #[must_use]
    pub fn dropped_warnings(&self) -> u64 {
        self.dropped_warnings
    }

    /// Splits the findings of `output` into those the input had
    /// ([`Compared::carried`]) and the rest ([`Compared::introduced`]), and
    /// reports how many errors and warnings `output` dropped.
    ///
    /// The origin of the output's `diagnostics_truncated` notice is the line
    /// that calls `compare`, since `Diagnostics::finish` is `#[track_caller]`.
    #[track_caller]
    #[must_use]
    pub fn compare(&self, output: Diagnostics) -> Compared {
        let (dropped_errors, dropped_warnings) =
            (output.dropped_errors(), output.dropped_warnings());
        let mut left = self.counts.clone();
        let (mut introduced, mut carried) = (Vec::new(), Vec::new());
        for record in output.finish() {
            match (left.get_mut(&record.diagnostic)).and_then(|at| at.get_mut(&record.location)) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    carried.push(record);
                }
                _ => introduced.push(record),
            }
        }
        Compared {
            introduced,
            carried,
            dropped_errors,
            dropped_warnings,
        }
    }
}

#[cfg(test)]
mod tests;
