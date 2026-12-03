//! The ops that write the content of a sheet the session added, as the
//! [`Book`] applies them: which sheet they are for, the style names they use,
//! and the refusals for what a sheet added cannot take.

use super::super::added::Run;
use super::super::content_op::{Content, ContentOp};
use super::super::fields::OpFault;
use super::super::stop::Stop;
use super::super::styles::Styles;
use super::super::styles_part::Open;
use super::Book;
use std::cell::RefCell;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Echo, Location, OpReason, OpRefusal};
use xlsx_graft_write::WriteLimits;

/// Looks the style names of a `rows` or `cell` op up in the styles the session
/// holds, and keeps the first failure of that: the styles part cannot be
/// opened, or takes no more cell formats.
struct Resolver<'a, R> {
    styles: &'a mut Styles,
    open: Open<'a, R>,
    failure: Option<Stop>,
}

impl<R: Read + Seek> Resolver<'_, R> {
    /// The cell format of the style `name`; `None` when it is not declared,
    /// and when the styles part fails (the failure is kept).
    fn lookup(&mut self, name: &str) -> Option<u32> {
        match self.styles.resolve(name, &mut self.open) {
            Ok(format) => format,
            Err(stop) => {
                self.failure.get_or_insert(stop);
                None
            }
        }
    }
}

/// What `read` makes of an op whose style names `lookup` resolves. When a
/// lookup failed because the styles part failed, `read` was given no cell
/// format for that name and may have returned an error for an undeclared
/// style; this function then returns the `Stop` of the styles part failure in
/// its place, and `read`'s result otherwise.
fn styled<R: Read + Seek, T>(
    styles: &mut Styles,
    open: Open<'_, R>,
    read: impl FnOnce(&dyn Fn(&str) -> Option<u32>) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let resolver = RefCell::new(Resolver {
        styles,
        open,
        failure: None,
    });
    let outcome = read(&|name| resolver.borrow_mut().lookup(name));
    match resolver.into_inner().failure {
        Some(stop) => Err(stop),
        None => outcome,
    }
}

impl<R: Read + Seek> Book<'_, R> {
    /// Applies the content op `content`, named `name`, of line `line`.
    ///
    /// # Errors
    ///
    /// The `Stop` for an op that is not valid or that the sheet refuses, and
    /// for the failure of the engine.
    pub(in super::super) fn content(
        &mut self,
        line: u64,
        name: &str,
        content: Content,
        styles: &mut Styles,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), Stop> {
        if self.placeholder {
            let fault = OpFault::at(OpReason::NoSheetAdded, "/op", "addSheet");
            return Err(Stop::in_op(line, name, fault));
        }
        let strict = self.edit(limits, diagnostics)?.strict();
        let Content { sheet, op } = content;
        let Some(added) = self.added.get_mut(&sheet) else {
            return Err(self.not_added(line, name, &sheet, &op));
        };
        let refuse = |pointer: &str, reason| Err(Stop::refused(line, name, pointer, reason, ""));
        let mut run = Run {
            line,
            op: name,
            cuts: Vec::new(),
        };
        let sheet = added.name.clone();
        let open = Open {
            package: &mut self.package,
            strict,
            limits,
            diagnostics: &mut *diagnostics,
            line,
            op: name,
        };
        let outcome = match op {
            ContentOp::Rows(line) => styled(styles, open, |lookup| {
                added.rows(&mut run, &line, lookup, &mut self.totals)
            }),
            ContentOp::Cell(cell) if cell.replace_format => {
                refuse("/replaceFormat", OpRefusal::FormatReplaceOnAddedSheet)
            }
            ContentOp::Cell(cell) => styled(styles, open, |lookup| {
                added.cell(&mut run, cell.at, &cell.tagged, lookup, &mut self.totals)
            }),
            ContentOp::Merge { clear_values, .. } if clear_values => {
                refuse("/clearValues", OpRefusal::ClearOnAddedSheet)
            }
            ContentOp::Merge { range, .. } => added.merge(&run, range, &mut self.totals),
            ContentOp::ColumnWidth { width: None, .. } => {
                refuse("/width", OpRefusal::WidthResetOnAddedSheet)
            }
            ContentOp::ColumnWidth {
                first,
                last,
                width: Some(width),
            } => added.column_width(&run, (first, last, width), &mut self.totals),
            ContentOp::Freeze(panes) => {
                added.freeze(panes);
                Ok(())
            }
            ContentOp::Protect(protection) => {
                added.protect(protection);
                Ok(())
            }
        };
        // An op that is refused ends the session with a failure, so the
        // cells it cut are not reported.
        let cuts = if outcome.is_ok() {
            run.cuts
        } else {
            Vec::new()
        };
        for cut in cuts {
            let place = cut.place.to_string();
            let location = Location::default()
                .with_line(line)
                .with_pointer(&cut.pointer)
                .with_place(&place);
            let truncated = Diagnostic::CellTruncated {
                sheet: Echo::new(&sheet),
            };
            diagnostics.push(truncated, location);
        }
        outcome
    }

    /// The refusal of a content op for the sheet `sheet`, which the session
    /// did not add: the workbook has no such sheet, or has it and the op writes
    /// only to a sheet the session added.
    fn not_added(&self, line: u64, name: &str, sheet: &str, op: &ContentOp) -> Stop {
        let folded = sheet.to_lowercase();
        let names = (self.structure.iter()).flat_map(|edit| edit.sheet_names());
        let exists = names.into_iter().any(|name| name.to_lowercase() == folded);
        let rows = matches!(op, ContentOp::Rows(_));
        let reason = match (exists, rows) {
            (false, _) => OpRefusal::SheetMissing,
            (true, true) => OpRefusal::RowsOnExistingSheet,
            // `cell`, `merge`, `columnWidth`, `freezePanes` and `protectSheet`
            // write only to a sheet the session added so far, so this arm
            // refuses them. Remove the arm when they write to the sheets the
            // workbook had.
            (true, false) => OpRefusal::SheetNotAdded,
        };
        Stop::refused(line, name, "/sheet", reason, "")
    }
}
