//! [`Asked`]: what a content op asks of the workbook besides the sheet it
//! writes to, which the workbook does once the sheet took the op.

use super::super::content_op::ContentOp;
use super::super::stop::Stop;
use super::refusal;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::structure::StructureEdit;

/// What a content op asks of the workbook.
pub(super) enum Asked {
    Nothing,
    /// `autoFilter`: the range is set as the defined name of the sheet's
    /// filter, which `None` removes.
    FilterName(Option<CellRange>),
    /// `addTable`: the name of the table is taken.
    TableName(String),
}

impl Asked {
    /// What `op` asks.
    pub(super) fn of(op: &ContentOp) -> Self {
        match op {
            ContentOp::AutoFilter(range) => Self::FilterName(*range),
            ContentOp::AddTable(table) => Self::TableName(table.name.clone()),
            _ => Self::Nothing,
        }
    }

    /// Does in `edit` what the op of line `line` asks, for its sheet `sheet`.
    ///
    /// # Errors
    ///
    /// The refusals of [`refusal::of_filter_name`] and
    /// [`refusal::of_table_name`].
    pub(super) fn carry_out(
        self,
        edit: &mut StructureEdit<'static>,
        sheet: &str,
        line: u64,
    ) -> Result<(), Stop> {
        match self {
            Self::Nothing => Ok(()),
            Self::FilterName(range) => (edit.set_filter_name(sheet, range))
                .map_err(|error| refusal::of_filter_name(&error, line)),
            Self::TableName(name) => (edit.add_table_name(sheet, &name))
                .map_err(|error| refusal::of_table_name(&error, line)),
        }
    }
}
