//! `Style::overlaid_by`: the attributes `later` states win, one attribute at a
//! time where `StylesEdit::cell_format` states them one at a time, and whole
//! where it states them whole; and laying the result over a cell format is the
//! same cell format as laying the two styles over it one after the other.

use crate::{
    Alignment, Border, BorderSide, BorderStyle, Color, Fill, Font, HorizontalAlignment,
    PatternType, Protection, Style, StyleLimits, StylesEdit, VerticalAlignment,
};

const PART: &str = concat!(
    r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<fonts count="2"><font><sz val="11"/><name val="Calibri"/><scheme val="minor"/></font>"#,
    r#"<font><b/><sz val="12"/><color rgb="FF112233"/><name val="Arial"/></font></fonts>"#,
    r#"<fills count="2"><fill><patternFill patternType="none"/></fill>"#,
    r#"<fill><patternFill patternType="gray125"/></fill></fills>"#,
    r#"<borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border>"#,
    r#"<border><left style="thin"><color rgb="FF000000"/></left><right/><top/><bottom/><diagonal/></border></borders>"#,
    r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
    r#"<cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
    r#"<xf numFmtId="0" fontId="1" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1">"#,
    r#"<alignment horizontal="left" indent="2"/><protection locked="0"/></xf></cellXfs>"#,
    "</styleSheet>"
);

fn side(style: BorderStyle) -> Option<BorderSide> {
    Some(BorderSide { style, color: None })
}

fn solid(argb: [u8; 4]) -> Fill {
    Fill::Pattern {
        pattern: PatternType::Solid,
        foreground: Some(Color::Rgb(argb)),
        background: None,
    }
}

/// An earlier style that states every attribute of a kind in part.
fn earlier() -> Style {
    Style {
        font: Some(Font {
            name: Some("Arial".into()),
            size: Some(10.0),
            bold: Some(true),
            italic: Some(true),
            ..Font::default()
        }),
        fill: Some(solid([255, 1, 2, 3])),
        border: Some(Border {
            left: side(BorderStyle::Thin),
            top: side(BorderStyle::Thick),
            diagonal_up: Some(true),
            ..Border::default()
        }),
        number_format: Some("0.00".into()),
        alignment: Some(Alignment {
            horizontal: Some(HorizontalAlignment::Left),
            wrap_text: Some(true),
            indent: Some(1),
            ..Alignment::default()
        }),
        protection: Some(Protection {
            locked: Some(false),
            hidden: None,
        }),
    }
}

/// A later style that states some of the same attributes and some others.
fn later() -> Style {
    Style {
        font: Some(Font {
            size: Some(14.0),
            bold: Some(false),
            strike: Some(true),
            ..Font::default()
        }),
        fill: Some(solid([255, 9, 8, 7])),
        border: Some(Border {
            left: side(BorderStyle::Dashed),
            bottom: side(BorderStyle::Hair),
            diagonal_down: Some(true),
            ..Border::default()
        }),
        number_format: None,
        alignment: Some(Alignment {
            horizontal: None,
            vertical: Some(VerticalAlignment::Top),
            wrap_text: Some(false),
            ..Alignment::default()
        }),
        protection: Some(Protection {
            locked: None,
            hidden: Some(true),
        }),
    }
}

#[test]
fn the_attributes_the_later_style_states_win_and_the_others_are_kept() {
    let expected = Style {
        font: Some(Font {
            name: Some("Arial".into()),
            size: Some(14.0),
            bold: Some(false),
            italic: Some(true),
            strike: Some(true),
            ..Font::default()
        }),
        fill: Some(solid([255, 9, 8, 7])),
        border: Some(Border {
            left: side(BorderStyle::Dashed),
            top: side(BorderStyle::Thick),
            bottom: side(BorderStyle::Hair),
            diagonal_up: Some(true),
            diagonal_down: Some(true),
            ..Border::default()
        }),
        number_format: Some("0.00".into()),
        alignment: Some(Alignment {
            horizontal: Some(HorizontalAlignment::Left),
            vertical: Some(VerticalAlignment::Top),
            wrap_text: Some(false),
            indent: Some(1),
            ..Alignment::default()
        }),
        protection: Some(Protection {
            locked: Some(false),
            hidden: Some(true),
        }),
    };
    assert_eq!(earlier().overlaid_by(&later()), expected);
}

#[test]
fn a_style_that_states_nothing_changes_nothing_and_a_style_laid_over_nothing_is_itself() {
    assert_eq!(earlier().overlaid_by(&Style::default()), earlier());
    assert_eq!(Style::default().overlaid_by(&later()), later());
    assert_eq!(
        Style::default().overlaid_by(&Style::default()),
        Style::default()
    );
}

#[test]
fn the_number_format_is_the_later_one_when_both_state_one() {
    let a = Style::number_format("0.0");
    let b = Style::number_format("@");
    assert_eq!(a.overlaid_by(&b).number_format.as_deref(), Some("@"));
}

/// The index of the cell format that `base` laid over by each style in turn is
/// and the index of `base` laid over by the styles combined, in one part.
fn both_ways(base: u32, first: &Style, second: &Style) -> (u32, u32) {
    let mut edit = StylesEdit::read(PART.as_bytes(), &StyleLimits::default()).unwrap();
    let middle = edit.cell_format(base, first).unwrap();
    let one_after_the_other = edit.cell_format(middle, second).unwrap();
    let combined = first.overlaid_by(second);
    (
        one_after_the_other,
        edit.cell_format(base, &combined).unwrap(),
    )
}

#[test]
fn laying_the_combined_style_over_a_format_is_the_same_format_as_laying_both_over_it() {
    for base in [0, 1] {
        let (one_after_the_other, combined) = both_ways(base, &earlier(), &later());
        assert_eq!(one_after_the_other, combined, "base {base}");
        let (one_after_the_other, combined) = both_ways(base, &later(), &earlier());
        assert_eq!(one_after_the_other, combined, "base {base}, reversed");
    }
}
