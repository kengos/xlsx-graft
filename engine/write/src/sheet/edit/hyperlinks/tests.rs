//! What a `HyperlinksEdit` holds of the links as they are removed; what is
//! written is in `sheet/edit/tests/hyperlinks.rs`.

use super::{HyperlinksEdit, Via};
use crate::sheet::CellRange;
use std::collections::BTreeSet;

#[test]
fn a_link_removed_is_not_looked_at_again() {
    let range = |text| CellRange::parse(text).unwrap();
    let at = |text| (Some(range(text)), Via::Nothing);
    let held = vec![at("A1"), (None, Via::Nothing), at("B1"), at("A1")];
    let mut links = HyperlinksEdit::new(held, BTreeSet::new());
    assert_eq!(links.remove(range("A1")), 2);
    let looked_at: Vec<usize> = links.index().iter().map(|(_, at)| *at).collect();
    assert_eq!(looked_at, [2]);
    assert_eq!(links.remove(range("A1")), 0);
    assert_eq!(links.removed, 2);
}
