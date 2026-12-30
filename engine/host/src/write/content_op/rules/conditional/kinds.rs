//! The rules of a `conditionalFormat` op that have keys of their own: the
//! color scale, the data bar and the icon set (with their points), `top` and
//! `bottom`, the average rules, the text rules and `timePeriod`.

use super::super::points::{self, ICON_SETS, Point};
use super::super::{limited, not_for_type};
use super::FormatRule;
use crate::write::fields::{Object, OpFault};
use crate::write::style_op::color;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::Color;

/// How a text rule compares a cell with its `text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum TextRule {
    Contains,
    NotContains,
    BeginsWith,
    EndsWith,
}

/// The periods a `timePeriod` rule takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum Period {
    Today,
    Yesterday,
    Tomorrow,
    Last7Days,
    ThisWeek,
    LastWeek,
    NextWeek,
    ThisMonth,
    LastMonth,
    NextMonth,
}

/// The names of the periods of a `timePeriod` rule.
#[cfg(test)]
pub(in crate::write::content_op::rules) fn period_names() -> Vec<&'static str> {
    PERIODS.iter().map(|(name, _)| *name).collect()
}

/// The periods by their names.
const PERIODS: [(&str, Period); 10] = [
    ("today", Period::Today),
    ("yesterday", Period::Yesterday),
    ("tomorrow", Period::Tomorrow),
    ("last7Days", Period::Last7Days),
    ("thisWeek", Period::ThisWeek),
    ("lastWeek", Period::LastWeek),
    ("nextWeek", Period::NextWeek),
    ("thisMonth", Period::ThisMonth),
    ("lastMonth", Period::LastMonth),
    ("nextMonth", Period::NextMonth),
];

/// The most UTF-16 code units of the `text` of a text rule.
const TEXT: usize = 255;

/// The points of a color scale.
pub(super) fn color_scale(root: &Object<'_>) -> Result<Vec<Point>, OpFault> {
    points::color_scale(root)
}

/// The data bar: its points, its color (needed) and whether it shows the
/// value, checked in that order.
pub(super) fn data_bar(root: &Object<'_>) -> Result<FormatRule, OpFault> {
    let points = points::data_bar(root)?;
    let color: Color = root.need("color", color::read(root, "color")?)?;
    let show_value = root.boolean("showValue")?.unwrap_or(true);
    Ok(FormatRule::DataBar {
        points,
        color,
        show_value,
    })
}

/// The icon set: its name (needed), its points, and whether it is reversed
/// and shows the value.
pub(super) fn icon_set(root: &Object<'_>) -> Result<FormatRule, OpFault> {
    let set = root.need("iconSet", root.enumerated("iconSet", &ICON_SETS)?)?;
    let points = points::icon_set(root, set)?;
    let reverse = root.boolean("reverse")?.unwrap_or(false);
    let show_value = root.boolean("showValue")?.unwrap_or(true);
    Ok(FormatRule::IconSet {
        set,
        points,
        reverse,
        show_value,
    })
}

/// `top` (`highest`) or `bottom`: the `rank`, which is 1 to 1,000, or 1 to 100
/// when it is a `percent`.
pub(super) fn ranked(root: &Object<'_>, highest: bool) -> Result<FormatRule, OpFault> {
    let rank = root.need("rank", root.whole("rank")?)?;
    let percent = root.boolean("percent")?.unwrap_or(false);
    let most = if percent { 100 } else { 1000 };
    let rank = u16::try_from(rank)
        .ok()
        .filter(|rank| (1..=most).contains(rank))
        .ok_or_else(|| {
            let hint = format!("1 to {most}");
            OpFault::at(OpReason::OutOfRange, &root.child("rank"), &hint)
        })?;
    Ok(if highest {
        FormatRule::Top { rank, percent }
    } else {
        FormatRule::Bottom { rank, percent }
    })
}

/// `aboveAverage` (`above`) or `belowAverage`: `orEqual` (also the average
/// itself) or `stdDev` (1 to 3 standard deviations from it), not both.
pub(super) fn average(root: &Object<'_>, above: bool) -> Result<FormatRule, OpFault> {
    if root.get("orEqual").is_some() && root.get("stdDev").is_some() {
        return Err(not_for_type(root, "stdDev", "orEqual"));
    }
    let or_equal = root.boolean("orEqual")?.unwrap_or(false);
    let std_dev = root
        .whole("stdDev")?
        .map(|found| {
            u8::try_from(found)
                .ok()
                .filter(|found| (1..=3).contains(found))
                .ok_or_else(|| OpFault::at(OpReason::OutOfRange, &root.child("stdDev"), "1 to 3"))
        })
        .transpose()?;
    Ok(FormatRule::Average {
        above,
        or_equal,
        std_dev,
    })
}

/// A text rule `kind`: its `text`, which is needed.
pub(super) fn text_rule(root: &Object<'_>, kind: TextRule) -> Result<FormatRule, OpFault> {
    let text = root.need("text", limited(root, "text", TEXT)?)?;
    Ok(FormatRule::Text { kind, text })
}

/// The `period` of a `timePeriod` rule, which is needed.
pub(super) fn period(root: &Object<'_>) -> Result<Period, OpFault> {
    root.need("period", root.enumerated("period", &PERIODS)?)
}
