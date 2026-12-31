//! [`Walk`]: which elements of a table part are the ones a change of the table
//! writes again, and the parts whose elements are not where the schema has
//! them, which are not changed.

use crate::sheet::{Resolved, in_main, in_markup};

/// A child of the root, in the order of the schema (ECMA-376-1:2016
/// §18.5.1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TableChild {
    AutoFilter,
    SortState,
    Columns,
    StyleInfo,
    Extensions,
}

impl TableChild {
    /// The child whose local name is `name`.
    fn of(name: &str) -> Option<Self> {
        match name {
            "autoFilter" => Some(Self::AutoFilter),
            "sortState" => Some(Self::SortState),
            "tableColumns" => Some(Self::Columns),
            "tableStyleInfo" => Some(Self::StyleInfo),
            "extLst" => Some(Self::Extensions),
            _ => None,
        }
    }
}

/// What an element of the part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// The root.
    Root,
    /// A child of the root.
    Child(TableChild),
    /// A `tableColumn` of the `tableColumns`.
    Column,
    /// Any other element.
    Other,
}

/// An element the schema does not have where it is: a root that is not a
/// `table`, a child of the root that is out of order, given twice or unknown,
/// an element of `tableColumns` that is not a `tableColumn`, or an element of
/// markup compatibility in one of these places, which may hold another
/// `autoFilter` or other columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Misplaced;

/// Where the reading of the part is.
#[derive(Debug, Default)]
pub(super) struct Walk {
    /// The elements open: 0 outside the root.
    depth: usize,
    /// The last child of the root the schema has, open or ended.
    last: Option<TableChild>,
    /// Whether the last child of the root, of any name, is the `tableColumns`.
    in_columns: bool,
}

impl Walk {
    /// The element whose name resolves to `name` starts; `opened` is whether
    /// it has an end tag.
    ///
    /// # Errors
    ///
    /// [`Misplaced`]; the walk goes on as for an element it does not know.
    pub(super) fn enter(
        &mut self,
        name: &Resolved<'_, '_>,
        opened: bool,
    ) -> Result<Place, Misplaced> {
        let depth = self.depth;
        self.depth = depth.saturating_add(usize::from(opened));
        let (namespace, local) = (&name.0, name.1.as_ref());
        let main = in_main(namespace);
        let foreign = !main && !in_markup(namespace);
        self.in_columns &= depth != 1;
        match depth {
            0 if main && local == "table" => Ok(Place::Root),
            0 => Err(Misplaced),
            1 if foreign => Ok(Place::Other),
            1 => {
                let child = TableChild::of(local).filter(|_| main);
                let child = child.filter(|&child| Some(child) > self.last);
                let child = child.ok_or(Misplaced)?;
                self.last = Some(child);
                self.in_columns = child == TableChild::Columns;
                Ok(Place::Child(child))
            }
            2 if !self.in_columns || foreign => Ok(Place::Other),
            2 if main && local == "tableColumn" => Ok(Place::Column),
            2 => Err(Misplaced),
            _ => Ok(Place::Other),
        }
    }

    /// An end tag closes an element.
    pub(super) fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}
