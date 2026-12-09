//! `Style::overlaid_by`: a style with a later one laid over it, as one style.

use super::{Alignment, Border, Font, Protection, Style};

impl Style {
    /// The style that is this one with `later` laid over it: what `later`
    /// states wins, and what it leaves out is what this one states.
    ///
    /// The attributes are taken one at a time where
    /// [`StylesEdit::cell_format`](crate::StylesEdit::cell_format) states them
    /// one at a time: each field of the font, each side of the border and its
    /// two diagonal directions, each attribute of the alignment and of the
    /// protection. The fill and the number format are stated whole. So laying
    /// the result over a cell format gives the cell format that laying this
    /// style and then `later` over it gives.
    #[must_use]
    pub fn overlaid_by(&self, later: &Style) -> Style {
        Style {
            font: merged(&self.font, &later.font, font_overlaid),
            fill: wins(&self.fill, &later.fill),
            border: merged(&self.border, &later.border, border_overlaid),
            number_format: wins(&self.number_format, &later.number_format),
            alignment: merged(&self.alignment, &later.alignment, alignment_overlaid),
            protection: merged(&self.protection, &later.protection, protection_overlaid),
        }
    }
}

/// `later` when it is stated, `earlier` when it is not.
fn wins<T: Clone>(earlier: &Option<T>, later: &Option<T>) -> Option<T> {
    later.clone().or_else(|| earlier.clone())
}

/// `both` of the two when both are stated, and `wins` otherwise.
fn merged<T: Clone>(
    earlier: &Option<T>,
    later: &Option<T>,
    both: impl Fn(&T, &T) -> T,
) -> Option<T> {
    match (earlier, later) {
        (Some(earlier), Some(later)) => Some(both(earlier, later)),
        _ => wins(earlier, later),
    }
}

fn font_overlaid(earlier: &Font, later: &Font) -> Font {
    Font {
        name: wins(&earlier.name, &later.name),
        size: wins(&earlier.size, &later.size),
        bold: wins(&earlier.bold, &later.bold),
        italic: wins(&earlier.italic, &later.italic),
        strike: wins(&earlier.strike, &later.strike),
        underline: wins(&earlier.underline, &later.underline),
        color: wins(&earlier.color, &later.color),
        vertical_align: wins(&earlier.vertical_align, &later.vertical_align),
    }
}

fn border_overlaid(earlier: &Border, later: &Border) -> Border {
    Border {
        left: wins(&earlier.left, &later.left),
        right: wins(&earlier.right, &later.right),
        top: wins(&earlier.top, &later.top),
        bottom: wins(&earlier.bottom, &later.bottom),
        diagonal: wins(&earlier.diagonal, &later.diagonal),
        diagonal_up: wins(&earlier.diagonal_up, &later.diagonal_up),
        diagonal_down: wins(&earlier.diagonal_down, &later.diagonal_down),
    }
}

fn alignment_overlaid(earlier: &Alignment, later: &Alignment) -> Alignment {
    Alignment {
        horizontal: wins(&earlier.horizontal, &later.horizontal),
        vertical: wins(&earlier.vertical, &later.vertical),
        wrap_text: wins(&earlier.wrap_text, &later.wrap_text),
        shrink_to_fit: wins(&earlier.shrink_to_fit, &later.shrink_to_fit),
        indent: wins(&earlier.indent, &later.indent),
        text_rotation: wins(&earlier.text_rotation, &later.text_rotation),
    }
}

fn protection_overlaid(earlier: &Protection, later: &Protection) -> Protection {
    Protection {
        locked: wins(&earlier.locked, &later.locked),
        hidden: wins(&earlier.hidden, &later.hidden),
    }
}
