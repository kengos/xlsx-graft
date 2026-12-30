//! `conditionalFormat`: one conditional format rule for a range. The keys the
//! `rule` does not take are `key_not_for_type`, then each rule is read as its
//! own shape says (`kinds.rs`). A rule that gives a cell a format needs the
//! `style` that names it; the color scale, the data bar and the icon set draw
//! their own look and take none.

mod kinds;
mod names;

use super::bound;
use super::points::{IconSetType, Point};
use super::{Comparison, comparison, range, reject_foreign};
use crate::write::content_op::{ContentOp, text};
use crate::write::fields::{Object, OpFault};
use names::{INSTEAD, RULES, RuleName, TAKEN_BY};
use xlsx_graft_style::Color;
use xlsx_graft_write::sheet::CellRange;

#[cfg(test)]
pub(super) use kinds::period_names;
pub(in crate::write) use kinds::{Period, TextRule};
#[cfg(test)]
pub(super) use names::rule_names;

/// The keys a `conditionalFormat` op takes.
pub(in crate::write) const CONDITIONAL_FORMAT_KEYS: &[&str] = &[
    "op",
    "sheet",
    "range",
    "rule",
    "operator",
    "min",
    "max",
    "value",
    "formula",
    "text",
    "rank",
    "percent",
    "orEqual",
    "stdDev",
    "period",
    "points",
    "color",
    "iconSet",
    "reverse",
    "showValue",
    "style",
    "stopIfTrue",
];

/// A conditional format rule of a range.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) struct FormatOp {
    pub(in crate::write) range: CellRange,
    pub(in crate::write) rule: FormatRule,
    /// The name of the declared style a cell gets when the rule holds; none
    /// for a rule that draws its own look.
    pub(in crate::write) style: Option<String>,
    pub(in crate::write) stop_if_true: bool,
}

/// What a conditional format rule tests, and the values it tests with.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) enum FormatRule {
    CellIs(Comparison),
    Expression(String),
    ColorScale(Vec<Point>),
    DataBar {
        /// The two points of the bar; none when the op gives none, which is
        /// the lowest and the highest value.
        points: Option<[Point; 2]>,
        color: Color,
        show_value: bool,
    },
    IconSet {
        set: IconSetType,
        points: Vec<Point>,
        reverse: bool,
        show_value: bool,
    },
    Top {
        rank: u16,
        percent: bool,
    },
    Bottom {
        rank: u16,
        percent: bool,
    },
    Average {
        above: bool,
        or_equal: bool,
        std_dev: Option<u8>,
    },
    UniqueValues,
    DuplicateValues,
    Text {
        kind: TextRule,
        text: String,
    },
    /// Cells that are blank (`true`) or not blank (`false`).
    Blanks(bool),
    /// Cells that are an error (`true`) or not an error (`false`).
    Errors(bool),
    TimePeriod(Period),
}

/// The `conditionalFormat` op `root` is, whose `sheet` is read already.
pub(in crate::write::content_op) fn read(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let range = range(root)?;
    let name = root.need("rule", root.enumerated("rule", &RULES)?)?;
    reject_foreign(root, name, &TAKEN_BY, (&RULES, &INSTEAD))?;
    let rule = rule(root, name)?;
    let (style, stop_if_true) = if name.is_visual() {
        (None, false)
    } else {
        let style = text(root, "style")?.to_owned();
        (Some(style), root.boolean("stopIfTrue")?.unwrap_or(false))
    };
    Ok(ContentOp::ConditionalFormat(FormatOp {
        range,
        rule,
        style,
        stop_if_true,
    }))
}

/// The rule `name`, read from `root`.
fn rule(root: &Object<'_>, name: RuleName) -> Result<FormatRule, OpFault> {
    Ok(match name {
        RuleName::CellIs => FormatRule::CellIs(comparison(root, &bound::CELL_IS)?),
        RuleName::Expression => FormatRule::Expression(text(root, "formula")?.to_owned()),
        RuleName::ColorScale => FormatRule::ColorScale(kinds::color_scale(root)?),
        RuleName::DataBar => kinds::data_bar(root)?,
        RuleName::IconSet => kinds::icon_set(root)?,
        RuleName::Top => kinds::ranked(root, true)?,
        RuleName::Bottom => kinds::ranked(root, false)?,
        RuleName::AboveAverage => kinds::average(root, true)?,
        RuleName::BelowAverage => kinds::average(root, false)?,
        RuleName::UniqueValues => FormatRule::UniqueValues,
        RuleName::DuplicateValues => FormatRule::DuplicateValues,
        RuleName::ContainsText => kinds::text_rule(root, TextRule::Contains)?,
        RuleName::NotContainsText => kinds::text_rule(root, TextRule::NotContains)?,
        RuleName::BeginsWith => kinds::text_rule(root, TextRule::BeginsWith)?,
        RuleName::EndsWith => kinds::text_rule(root, TextRule::EndsWith)?,
        RuleName::ContainsBlanks => FormatRule::Blanks(true),
        RuleName::NotContainsBlanks => FormatRule::Blanks(false),
        RuleName::ContainsErrors => FormatRule::Errors(true),
        RuleName::NotContainsErrors => FormatRule::Errors(false),
        RuleName::TimePeriod => FormatRule::TimePeriod(kinds::period(root)?),
    })
}
