//! `write_dimension`: the text of the `ref`, and the prefix before the
//! element name.

use super::{cell, written};
use crate::sheet::dimension::write_dimension;

#[test]
fn a_dimension_is_a_cell_a_range_or_a1_when_there_is_no_cell() {
    let b3 = cell("B3");
    let c10 = cell("C10");
    for (cells, expected) in [
        (None, "A1"),
        (Some((b3, b3)), "B3"),
        (Some((cell("A1"), c10)), "A1:C10"),
        (Some((b3, c10)), "B3:C10"),
    ] {
        assert_eq!(
            written(|out| write_dimension(out, "", cells)),
            format!(r#"<dimension ref="{expected}"/>"#)
        );
    }
}

#[test]
fn the_prefix_is_written_before_the_element_name() {
    assert_eq!(
        written(|out| write_dimension(out, "x:", None)),
        r#"<x:dimension ref="A1"/>"#
    );
}
