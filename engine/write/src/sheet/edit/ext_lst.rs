//! The `extLst` of a worksheet, for the lists of rules in it: an `ext` of each
//! kind of list, told by its `uri`, holding one list of the x14 namespace.
//! `ext_lst/scan.rs` reads the rules, `ext_lst/stream.rs` writes them.

mod scan;
mod stream;

pub(super) use scan::ExtLstScan;
pub(super) use stream::{stream, write_new};

use super::rule_list::RuleList;

/// A kind of list of rules in an `ext`: the `uri` of the `ext`, and the local
/// names of the list and its rules, both in the x14 namespace.
#[derive(Debug, Clone, Copy)]
pub(super) struct ExtList {
    pub(super) uri: &'static str,
    pub(super) list: &'static str,
    pub(super) item: &'static str,
}

/// The list of one kind of an `extLst` that is being written.
#[derive(Debug)]
pub(super) struct ExtEdit<'a> {
    pub(super) of: ExtList,
    /// Whether an `ext` of the kind has an element besides the list.
    pub(super) others: bool,
    pub(super) rules: &'a mut RuleList,
}
