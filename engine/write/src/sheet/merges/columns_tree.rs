//! [`ColumnsTree`]: for each of the 16,384 columns of a sheet, the greatest
//! value written to it, with a value written to a run of columns and the
//! greatest over a run of columns each in O(log 16,384).

/// The columns of a sheet, a power of two so that the tree is complete.
const LEAVES: usize = 16_384;

/// A value: the bottom row of a range and its position among the ranges.
/// `None` is less than any value.
pub(crate) type Value = Option<(u32, usize)>;

/// The greatest value written to each column.
///
/// A value written to a run of columns is kept in the O(log) nodes that
/// cover the run (`tag`, which applies to every column of the node), and each
/// node also keeps the greatest value written anywhere in it (`best`), so
/// that the greatest over a run is the `best` of the nodes that cover it and
/// the `tag` of the nodes above them.
#[derive(Debug)]
pub(crate) struct ColumnsTree {
    /// For each node, the greatest value written to all the columns of the
    /// node at once.
    tag: Vec<Value>,
    /// For each node, the greatest value written to any column of the node.
    best: Vec<Value>,
}

impl ColumnsTree {
    /// A tree with no value written.
    pub(crate) fn new() -> Self {
        Self {
            tag: vec![None; 2 * LEAVES],
            best: vec![None; 2 * LEAVES],
        }
    }

    /// The leaf of the column `column`, from 1, clamped to columns 1 to
    /// 16,384.
    fn leaf(column: u16) -> usize {
        usize::from(column.saturating_sub(1)).min(LEAVES - 1) + LEAVES
    }

    /// Writes `value` to the columns `first` to `last`, from 1, where it
    /// replaces a value that is less.
    pub(crate) fn raise(&mut self, (first, last): (u16, u16), value: (u32, usize)) {
        let value = Some(value);
        let (mut low, mut high) = (Self::leaf(first), Self::leaf(last) + 1);
        while low < high {
            if low & 1 == 1 {
                self.cover(low, value);
                low += 1;
            }
            if high & 1 == 1 {
                high -= 1;
                self.cover(high, value);
            }
            low >>= 1;
            high >>= 1;
        }
        for leaf in [Self::leaf(first), Self::leaf(last)] {
            let mut node = leaf >> 1;
            while node >= 1 {
                self.best[node] = self.best[node].max(value);
                node >>= 1;
            }
        }
    }

    /// Writes `value` to all the columns of `node`.
    fn cover(&mut self, node: usize, value: Value) {
        self.tag[node] = self.tag[node].max(value);
        self.best[node] = self.best[node].max(value);
    }

    /// The greatest value written to any of the columns `first` to `last`,
    /// from 1; `None` when none was.
    pub(crate) fn max(&self, (first, last): (u16, u16)) -> Value {
        let mut found = None;
        let (mut low, mut high) = (Self::leaf(first), Self::leaf(last) + 1);
        while low < high {
            if low & 1 == 1 {
                found = found.max(self.best[low]);
                low += 1;
            }
            if high & 1 == 1 {
                high -= 1;
                found = found.max(self.best[high]);
            }
            low >>= 1;
            high >>= 1;
        }
        // A value written to a node above the nodes that cover the run applies
        // to every column of that node. The ancestors of the leaves of `first`
        // and `last` include every ancestor of the nodes that cover the run,
        // so their `tag`s are the values written to a node above those nodes.
        for leaf in [Self::leaf(first), Self::leaf(last)] {
            let mut node = leaf >> 1;
            while node >= 1 {
                found = found.max(self.tag[node]);
                node >>= 1;
            }
        }
        found
    }
}
