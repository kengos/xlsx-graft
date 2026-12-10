//! `PendingFormats`: what a cell holds after the ops that replace or overlay
//! its format.

use super::{Pending, PendingFormats};
use xlsx_graft_cell::CellRef;
use xlsx_graft_style::{Font, Style};

fn at(text: &str) -> CellRef {
    CellRef::parse(text).unwrap()
}

fn font(bold: Option<bool>, size: Option<f64>) -> Style {
    Style {
        font: Some(Font {
            bold,
            size,
            ..Font::default()
        }),
        ..Style::default()
    }
}

/// The base, the style and the line the cell `text` holds.
fn held(formats: &PendingFormats, text: &str) -> (Option<u32>, Option<Style>, u64) {
    let Pending { base, style, line } = formats.cells.get(&at(text)).unwrap();
    (*base, style.clone(), *line)
}

#[test]
fn styles_laid_over_one_cell_are_laid_over_each_other_and_the_line_is_the_last() {
    let mut formats = PendingFormats::default();
    formats.overlay(at("B3"), &font(Some(true), Some(9.0)), 4);
    assert_eq!(
        held(&formats, "B3"),
        (None, Some(font(Some(true), Some(9.0))), 4)
    );
    formats.overlay(at("B3"), &font(None, Some(12.0)), 6);
    formats.overlay(at("C3"), &font(Some(false), None), 7);
    assert_eq!(
        held(&formats, "B3"),
        (None, Some(font(Some(true), Some(12.0))), 6)
    );
    assert_eq!(
        held(&formats, "C3"),
        (None, Some(font(Some(false), None)), 7)
    );
    assert_eq!(formats.cells.len(), 2);
}

#[test]
fn a_replacement_is_the_base_of_the_overlays_after_it_and_discards_the_ones_before_it() {
    let mut formats = PendingFormats::default();
    formats.overlay(at("B3"), &font(Some(true), None), 2);
    formats.replace(at("B3"), 5);
    assert_eq!(held(&formats, "B3"), (Some(5), None, 0));
    formats.overlay(at("B3"), &font(None, Some(8.0)), 9);
    assert_eq!(
        held(&formats, "B3"),
        (Some(5), Some(font(None, Some(8.0))), 9)
    );
}

#[test]
fn the_last_row_is_the_row_of_the_last_cell_whose_format_is_replaced_or_overlaid_and_0_for_none() {
    let mut formats = PendingFormats::default();
    assert_eq!(formats.last_row(), 0);
    formats.overlay(at("C7"), &font(Some(true), None), 3);
    assert_eq!(formats.last_row(), 7);
    formats.replace(at("A40"), 2);
    assert_eq!(formats.last_row(), 40);
    // A cell with a lower row and a higher column does not change the last row.
    formats.overlay(at("ZZ9"), &font(None, Some(9.0)), 4);
    assert_eq!(formats.last_row(), 40);
}
