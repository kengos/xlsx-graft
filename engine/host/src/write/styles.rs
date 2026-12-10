//! The styles a session declared, and the cell formats they become in the
//! styles part of the workbook.
//!
//! A `style` is added to the styles part of the workbook (the part is read,
//! or, for a workbook that has none, made from the built-in one, named
//! `/xl/styles.xml` or, when a part of the package has that name already, the
//! first of `/xl/styles2.xml`, `/xl/styles3.xml`, … that is free) when the
//! first `rows` or `cell` op uses it: a style that no op uses changes
//! nothing.

use super::arrays::DynamicArrays;
use super::fields::OpFault;
use super::report::StylesPartReport;
use super::stop::Stop;
use super::styles_part::{Open, StylesPart};
use crate::rows::Lookups;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_package::Package;
use xlsx_graft_style::Style;
use xlsx_graft_write::{PackageEdit, WriteError, WriteLimits};

/// Looks the style names of a `rows` or `cell` op up in the styles the session
/// holds, and the `cm` of a dynamic array formula in its metadata, and keeps
/// the first failure of that: the styles part cannot be opened or takes no
/// more cell formats, or the metadata part cannot be read.
struct Resolver<'a, R> {
    styles: &'a mut Styles,
    arrays: &'a mut DynamicArrays,
    open: Open<'a, R>,
    failure: Option<Stop>,
}

impl<R: Read + Seek> Resolver<'_, R> {
    /// The cell format of the style `name`; `None` when it is not declared,
    /// and when the styles part cannot be read or takes no more cell formats
    /// (the failure is kept).
    fn lookup(&mut self, name: &str) -> Option<u32> {
        match self.styles.resolve(name, &mut self.open) {
            Ok(format) => format,
            Err(stop) => {
                self.failure.get_or_insert(stop);
                None
            }
        }
    }

    /// The `cm` of the cell of a dynamic array formula; 1 when the metadata
    /// part cannot be read (the failure is kept). After a failure of the
    /// metadata part or of the styles part the workbook is not read again for
    /// the next formula: the failure is the result of the op, so the number
    /// is not used.
    fn array(&mut self) -> NonZeroU32 {
        if self.failure.is_some() {
            return NonZeroU32::MIN;
        }
        match self.arrays.number(&mut self.open) {
            Ok(number) => number,
            Err(stop) => {
                self.failure.get_or_insert(stop);
                NonZeroU32::MIN
            }
        }
    }
}

/// What `read` makes of an op whose style names and dynamic array numbers the
/// lookups resolve; `formula_results` says whether the `result` of a formula
/// is written. When a lookup failed because the styles part could not be read
/// or took no more cell formats, or because the metadata part could not be
/// read, `read` was given no cell format for that name (and may have returned
/// an error for an undeclared style) or the number 1; this function then
/// returns the `Stop` of that failure in its place, and `read`'s result
/// otherwise.
pub(super) fn styled<R: Read + Seek, T>(
    (styles, arrays): (&mut Styles, &mut DynamicArrays),
    open: Open<'_, R>,
    formula_results: bool,
    read: impl FnOnce(&Lookups<'_>) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let resolver = RefCell::new(Resolver {
        styles,
        arrays,
        open,
        failure: None,
    });
    let style = |name: &str| resolver.borrow_mut().lookup(name);
    let dynamic_array = || resolver.borrow_mut().array();
    let outcome = read(&Lookups {
        style: &style,
        dynamic_array: &dynamic_array,
        formula_results,
    });
    match resolver.into_inner().failure {
        Some(stop) => Err(stop),
        None => outcome,
    }
}

/// A declared style: what it changes, and the cell format it is once an op
/// has used it.
struct Declared {
    style: Style,
    /// The index of the cell format in the styles part: `None` until a
    /// `rows` or `cell` op uses the style for the first time.
    format: Option<u32>,
}

/// The styles declared so far, by name. A name is compared as written, letter
/// case included. Declaring a style changes nothing in the workbook: the
/// styles part is opened, and the style added to it, when the first op that
/// writes a cell uses the style.
#[derive(Default)]
pub(super) struct Styles {
    by_name: BTreeMap<String, Declared>,
    /// The styles part, once an op used a style.
    part: Option<StylesPart>,
}

impl Styles {
    /// Declares `style` as `name`; `style_name_taken` when an earlier op
    /// declared `name`.
    pub(super) fn declare(&mut self, name: &str, style: Style) -> Result<(), OpFault> {
        if self.by_name.contains_key(name) {
            return Err(OpFault::at(OpReason::StyleNameTaken, "/name", ""));
        }
        let declared = Declared {
            style,
            format: None,
        };
        self.by_name.insert(name.to_owned(), declared);
        Ok(())
    }

    /// The index of the cell format the style `name` is, adding it to the
    /// styles part when this is its first use (and opening the part when it is
    /// the first style used); `None` when no op declared `name`. The `Stop` is
    /// what stops the session when the styles part cannot take the style.
    pub(super) fn resolve<R: Read + Seek>(
        &mut self,
        name: &str,
        open: &mut Open<'_, R>,
    ) -> Result<Option<u32>, Stop> {
        let Some(declared) = self.by_name.get_mut(name) else {
            return Ok(None);
        };
        if let Some(format) = declared.format {
            return Ok(Some(format));
        }
        let part = Self::opened(&mut self.part, open)?;
        let added = part.edit_mut().cell_format(0, &declared.style);
        let format = added.map_err(|error| open.style_stop(error, None))?;
        declared.format = Some(format);
        Ok(Some(format))
    }

    /// The styles part in `part`, opened now when no op opened it.
    fn opened<'p, R: Read + Seek>(
        part: &'p mut Option<StylesPart>,
        open: &mut Open<'_, R>,
    ) -> Result<&'p mut StylesPart, Stop> {
        match part {
            Some(part) => Ok(part),
            None => Ok(part.insert(StylesPart::open(open)?)),
        }
    }

    /// The style declared as `name`; `None` when no op declared it.
    pub(super) fn declared(&self, name: &str) -> Option<&Style> {
        self.by_name.get(name).map(|declared| &declared.style)
    }

    /// The index of the cell format that is the cell format `base` of the
    /// styles part with `style` laid over it, added to the part when it has
    /// none equal (and the part opened when no op opened it). The refusal of a
    /// list that would be too long is at the `/style` of the op `open` names.
    ///
    /// # Errors
    ///
    /// The `Stop` that ends the session when the part cannot be opened or
    /// takes no more items, or has no cell format `base`.
    pub(super) fn overlay<R: Read + Seek>(
        &mut self,
        base: u32,
        style: &Style,
        open: &mut Open<'_, R>,
    ) -> Result<u32, Stop> {
        let part = Self::opened(&mut self.part, open)?;
        let added = part.edit_mut().cell_format(base, style);
        added.map_err(|error| open.style_stop_at(error, None, "/style"))
    }

    /// The cell formats of the styles part of the workbook as it is saved:
    /// those of the part the ops opened, or, when no op used a style, those of
    /// the part the workbook has, which `package` holds. `None` when they
    /// cannot be counted.
    pub(super) fn report<R: Read + Seek>(
        &self,
        package: &mut Package<R>,
        limits: &WriteLimits,
    ) -> Option<StylesPartReport> {
        match &self.part {
            Some(part) => Some(part.report()),
            None => {
                let cell_formats = StylesPart::count(package, limits)?;
                Some(StylesPartReport {
                    cell_formats,
                    cell_formats_added: 0,
                })
            }
        }
    }

    /// Gives `edit` the styles part with the cell formats the ops added: the
    /// part the workbook has is replaced, and a part the workbook lacked is
    /// added. Nothing changes when no op added a cell format.
    ///
    /// # Errors
    ///
    /// The engine's error of replacing or adding the part.
    pub(super) fn write<R: Read + Seek>(
        self,
        edit: &mut PackageEdit<'static, R>,
    ) -> Result<(), WriteError> {
        match self.part {
            Some(part) if part.cell_formats_added() > 0 => part.write(edit),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
