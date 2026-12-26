//! The data validations of a `SheetEdit`: the list of SpreadsheetML itself
//! and that of the x14 extension, each the rules the part has and those the
//! calls added, checked as each call is made.

mod scan;

use super::SheetEdit;
use super::apply::Rw;
use super::ext_lst::{self, ExtEdit, ExtList};
use super::name::{Resolved, is_main};
use super::rule_list::{AddedForm, RuleList};
use crate::error::WriteError;
use crate::sheet::rule_ranges::RuleRanges;
use crate::sheet::validation::{LIMIT, URI};
use crate::sheet::{CellRange, DataValidation, SheetError};
use crate::structure::SheetChanges;
use std::io::Write;
use xlsx_graft_spool::SpoolFactory;
use xlsx_graft_xml::events::BytesStart;

pub(super) use scan::RuleScan;

/// The list of the x14 extension.
const EXTENSION: ExtList = ExtList {
    uri: URI,
    list: "dataValidations",
    item: "dataValidation",
};

/// The data validations of the sheet and what the calls did to them.
#[derive(Debug)]
pub(super) struct Validations {
    /// The prefix and `:`, or `""`, of the elements of SpreadsheetML itself
    /// that are added: that of the part's `dataValidations`, or the root's
    /// when the part has none.
    prefix: String,
    plain: RuleList,
    extension: RuleList,
    /// Whether an `ext` of the data validations has another element.
    ext_others: bool,
    /// How many child elements the `extLst` has.
    exts: usize,
}

/// Whether a name is that of a rule of SpreadsheetML itself.
fn is_validation(name: &Resolved<'_, '_>) -> bool {
    is_main(name, "dataValidation")
}

impl Validations {
    pub(super) fn new(prefix: String, scan: RuleScan) -> Self {
        let exts = scan.ext_lst.exts;
        // `RuleScan` reads one kind of list.
        let lists = scan.ext_lst.lists.into_iter();
        let (rules, ext_others) = lists
            .map(|list| (list.rules, list.others))
            .next()
            .unwrap_or_default();
        Self {
            prefix: scan.plain_prefix.unwrap_or(prefix),
            plain: RuleList::new(scan.plain),
            extension: RuleList::new(rules),
            ext_others,
            exts,
        }
    }

    pub(super) fn plain_changed(&self) -> bool {
        self.plain.changed()
    }

    pub(super) fn extension_changed(&self) -> bool {
        self.extension.changed()
    }

    pub(super) fn changed(&self) -> bool {
        self.plain_changed() || self.extension_changed()
    }

    /// Adds `validation`, as `SheetEdit::add_data_validation` says.
    fn add(
        &mut self,
        validation: &DataValidation,
        spools: &mut dyn SpoolFactory,
        spill_at: u64,
    ) -> Result<(), WriteError> {
        let ranges = validation.sqref().ranges();
        let over = self.plain.over() || self.extension.over();
        let list = if validation.is_extension() {
            &self.extension
        } else {
            &self.plain
        };
        if list.count() >= LIMIT {
            return Err(WriteError::TooManyDataValidations { limit: LIMIT });
        }
        if over || !list.room(ranges.len()) {
            return Err(too_many_ranges().into());
        }
        let overlap = self.plain.overlap(ranges);
        if let Some((range, other)) = overlap.or_else(|| self.extension.overlap(ranges)) {
            return Err(SheetError::DataValidationOverlap { range, other }.into());
        }
        let mut element = Vec::new();
        validation.write_held(&mut element, &self.prefix)?;
        let list = if validation.is_extension() {
            &mut self.extension
        } else {
            &mut self.plain
        };
        list.add(validation.sqref(), &element, spools, spill_at)
    }

    /// Removes the rules in `range`, as
    /// `SheetEdit::remove_data_validations` says.
    fn remove(&mut self, range: CellRange) -> Result<(), SheetError> {
        if self.plain.over() || self.extension.over() {
            return Err(too_many_ranges());
        }
        let partly = |rule| SheetError::RulePartlyInRange { range, rule };
        let plain = self.plain.inside(range).map_err(partly)?;
        let extension = self.extension.inside(range).map_err(partly)?;
        if plain.is_empty() && extension.is_empty() {
            return Err(SheetError::DataValidationMissing { range });
        }
        self.plain.remove(&plain);
        self.extension.remove(&extension);
        Ok(())
    }

    /// Writes a new `dataValidations`, `prefix` before its name, for a part
    /// that has none.
    pub(super) fn write_new(
        &mut self,
        out: &mut dyn Write,
        prefix: &str,
    ) -> Result<(), WriteError> {
        let count = self.plain.count();
        write!(out, "<{prefix}dataValidations count=\"{count}\">")?;
        self.plain.write_added(out, AddedForm::AS_HELD)?;
        write!(out, "</{prefix}dataValidations>")?;
        Ok(())
    }

    /// Writes the `dataValidations` `element` of the part.
    pub(super) fn stream(
        &mut self,
        rw: &mut Rw<'_>,
        element: (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        let added = AddedForm::AS_HELD;
        let of = ("dataValidations", is_validation);
        self.plain.stream(rw, of, element, added)
    }

    /// Writes a new `extLst`, `prefix` before its name, for a part that has
    /// none.
    pub(super) fn write_new_ext_lst(
        &mut self,
        out: &mut dyn Write,
        prefix: &str,
    ) -> Result<(), WriteError> {
        let edit = ExtEdit {
            of: EXTENSION,
            others: self.ext_others,
            rules: &mut self.extension,
        };
        ext_lst::write_new(out, prefix, &mut [edit])
    }

    /// Writes the `extLst` `element` of the part.
    pub(super) fn stream_ext_lst(
        &mut self,
        rw: &mut Rw<'_>,
        element: (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        let edit = ExtEdit {
            of: EXTENSION,
            others: self.ext_others,
            rules: &mut self.extension,
        };
        ext_lst::stream(rw, self.exts, &mut [edit], element)
    }
}

/// The error of a sheet whose rules have too many ranges.
fn too_many_ranges() -> SheetError {
    SheetError::RuleRangesTooMany {
        limit: RuleRanges::LIMIT,
    }
}

impl SheetEdit {
    /// Adds `validation` to the sheet: to its `dataValidations`, or to the
    /// list of the x14 extension in its `extLst`, as
    /// [`DataValidation::is_extension`] says. The rule is held as XML, in
    /// memory until the XML of its list would pass `part_spill_bytes` of the
    /// limits of the edit, then in a spool of `spools`.
    ///
    /// The ranges held are searched with an index, so most calls compare few of
    /// them. At worst (many held ranges lie around the ranges of `validation`
    /// without sharing a cell with them) every range of `validation` is
    /// compared with every range held, at most 262,144 in each list.
    ///
    /// The rules added are read back when the package is written:
    /// `PackageEdit::finish` returns [`WriteError::Spool`] when that fails.
    ///
    /// # Errors
    ///
    /// The first of these that applies, and nothing changes:
    /// [`WriteError::TooManyDataValidations`] for a 65,535th rule of a list;
    /// [`WriteError::Sheet`] with [`SheetError::RuleRangesTooMany`] when the
    /// rules of the list would have more than 262,144 ranges, or a list of the
    /// part already has; [`WriteError::Sheet`] with
    /// [`SheetError::DataValidationOverlap`] when `validation` shares a cell
    /// with a rule of either list that was not removed, one of the part or one
    /// added; [`WriteError::Spool`] when the scratch storage fails.
    ///
    /// A rule of the part with a range that cannot be read, a rule inside an
    /// `mc:AlternateContent`, and the rules of a `dataValidations` that is
    /// wrapped in one, are not compared ([`SheetEdit::apply`] refuses the part
    /// when the list that holds the `mc:AlternateContent` is written again).
    /// Rules of the part are not compared with each other, nor the ranges of
    /// one rule.
    pub fn add_data_validation(
        &mut self,
        validation: &DataValidation,
        spools: &mut dyn SpoolFactory,
    ) -> Result<(), WriteError> {
        let spill_at = self.limits.part_spill_bytes;
        self.validations.add(validation, spools, spill_at)
    }

    /// Has `PackageEdit::finish` write each formula of the rules added with
    /// the renames and deletes of `changes` that were made after its rule was
    /// added ([`DataValidation::added_after`]): a rename writes the new name,
    /// a delete `#REF!`. A rule given no `added_after` is written as it is,
    /// and so are the rules of the part, which
    /// [`StructureEdit::apply`](crate::structure::StructureEdit::apply)
    /// rewrites. A `#REF!` written into a rule asks for no recalculation.
    ///
    /// `PackageEdit::finish` returns [`WriteError::RuleFormulaTooLong`] when
    /// a formula is then longer than 8,192 UTF-16 code units.
    pub fn follow_sheet_changes(&mut self, changes: SheetChanges) {
        self.validations.extension.follow(changes);
    }

    /// Removes every data validation, of both lists, whose ranges are all in
    /// `range`: the part's and those added to this `SheetEdit`. A list, an
    /// `ext` and an `extLst` left with nothing are not written. The ranges of
    /// a removed rule still count toward the 262,144 ranges of its list.
    ///
    /// A rule of the part with a range that cannot be read is kept, and is not
    /// an error.
    ///
    /// The ranges held are searched with an index; at worst the time is in
    /// proportion to the number of ranges held.
    ///
    /// # Errors
    ///
    /// Nothing changes after one. [`SheetError::RuleRangesTooMany`] when a list
    /// of the part has more than 262,144 ranges;
    /// [`SheetError::RulePartlyInRange`] for a rule that shares a cell with
    /// `range` and is not all in it; [`SheetError::DataValidationMissing`] when
    /// no rule is in `range`.
    pub fn remove_data_validations(&mut self, range: CellRange) -> Result<(), SheetError> {
        self.validations.remove(range)
    }
}
