//! [`TableChild`]: the children of the root of a table part that an edit of it
//! rewrites, and how far each change reads them.

use crate::sheet::{Reach, Resolved, is_main};

/// A child of a `table` that an edit rewrites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableChild {
    AutoFilter,
    SortState,
    TableColumns,
}

/// What an edit does to a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    /// Gives it another range, over the same columns.
    Extend,
    /// Gives it other rows, over its columns in another order.
    Replace,
}

impl TableChild {
    /// The child the name `name` is.
    pub(super) fn of(name: &Resolved<'_, '_>) -> Option<Self> {
        let kinds = [
            (Self::AutoFilter, "autoFilter"),
            (Self::SortState, "sortState"),
            (Self::TableColumns, "tableColumns"),
        ];
        let mut kinds = kinds.into_iter();
        kinds.find_map(|(kind, local)| is_main(name, local).then_some(kind))
    }
}

impl Purpose {
    /// The children that the change rewrites, or drops.
    pub(super) fn rewrites(self) -> &'static [TableChild] {
        match self {
            Self::Extend => &[TableChild::AutoFilter],
            Self::Replace => &[
                TableChild::AutoFilter,
                TableChild::SortState,
                TableChild::TableColumns,
            ],
        }
    }

    /// How far the change reads or rewrites a child of the kind `kind`. The
    /// `ref` of the `autoFilter` is rewritten, and its content is copied for
    /// [`Extend`](Self::Extend); for [`Replace`](Self::Replace) the buttons of
    /// its `filterColumn`s are kept, and the `tableColumn`s are copied whole in
    /// another order. A `sortState` is copied or dropped whole. Excel keeps an
    /// `mc:AlternateContent` inside a `filterColumn` for an icon filter, and
    /// inside a `sortState` (MS-XLSX 2.2.4.10).
    pub(super) fn reach(self, kind: TableChild) -> Reach {
        match (self, kind) {
            (Self::Replace, TableChild::AutoFilter | TableChild::TableColumns) => Reach::Children,
            _ => Reach::StartTag,
        }
    }
}
