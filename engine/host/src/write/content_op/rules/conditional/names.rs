//! The rules of a `conditionalFormat` op by their names, and the keys each
//! takes.

/// The rules of a `conditionalFormat` op.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RuleName {
    CellIs,
    Expression,
    ColorScale,
    DataBar,
    IconSet,
    Top,
    Bottom,
    AboveAverage,
    BelowAverage,
    UniqueValues,
    DuplicateValues,
    ContainsText,
    NotContainsText,
    BeginsWith,
    EndsWith,
    ContainsBlanks,
    NotContainsBlanks,
    ContainsErrors,
    NotContainsErrors,
    TimePeriod,
}

impl RuleName {
    /// Whether the rule draws its own look (a color scale, a data bar or an
    /// icon set), and so takes no `style`.
    pub(super) fn is_visual(self) -> bool {
        VISUAL.contains(&self)
    }
}

/// The rules by their names, in the order the hints list them.
pub(super) const RULES: [(&str, RuleName); 20] = [
    ("cellIs", RuleName::CellIs),
    ("expression", RuleName::Expression),
    ("colorScale", RuleName::ColorScale),
    ("dataBar", RuleName::DataBar),
    ("iconSet", RuleName::IconSet),
    ("top", RuleName::Top),
    ("bottom", RuleName::Bottom),
    ("aboveAverage", RuleName::AboveAverage),
    ("belowAverage", RuleName::BelowAverage),
    ("uniqueValues", RuleName::UniqueValues),
    ("duplicateValues", RuleName::DuplicateValues),
    ("containsText", RuleName::ContainsText),
    ("notContainsText", RuleName::NotContainsText),
    ("beginsWith", RuleName::BeginsWith),
    ("endsWith", RuleName::EndsWith),
    ("containsBlanks", RuleName::ContainsBlanks),
    ("notContainsBlanks", RuleName::NotContainsBlanks),
    ("containsErrors", RuleName::ContainsErrors),
    ("notContainsErrors", RuleName::NotContainsErrors),
    ("timePeriod", RuleName::TimePeriod),
];

/// The names of the rules of a `conditionalFormat` op.
#[cfg(test)]
pub(in crate::write::content_op::rules) fn rule_names() -> Vec<&'static str> {
    RULES.iter().map(|(name, _)| *name).collect()
}

/// The rules that draw their own look.
const VISUAL: &[RuleName] = &[RuleName::ColorScale, RuleName::DataBar, RuleName::IconSet];

/// The rules that give a cell a format, which is the `style`.
const STYLED: &[RuleName] = &[
    RuleName::CellIs,
    RuleName::Expression,
    RuleName::Top,
    RuleName::Bottom,
    RuleName::AboveAverage,
    RuleName::BelowAverage,
    RuleName::UniqueValues,
    RuleName::DuplicateValues,
    RuleName::ContainsText,
    RuleName::NotContainsText,
    RuleName::BeginsWith,
    RuleName::EndsWith,
    RuleName::ContainsBlanks,
    RuleName::NotContainsBlanks,
    RuleName::ContainsErrors,
    RuleName::NotContainsErrors,
    RuleName::TimePeriod,
];

const TEXTS: &[RuleName] = &[
    RuleName::ContainsText,
    RuleName::NotContainsText,
    RuleName::BeginsWith,
    RuleName::EndsWith,
];
const RANKS: &[RuleName] = &[RuleName::Top, RuleName::Bottom];
const AVERAGES: &[RuleName] = &[RuleName::AboveAverage, RuleName::BelowAverage];

/// For each key that only some rules take, in byte order of the keys, the
/// rules that take it.
pub(super) const TAKEN_BY: [(&str, &[RuleName]); 18] = [
    ("color", &[RuleName::DataBar]),
    ("formula", &[RuleName::Expression]),
    ("iconSet", &[RuleName::IconSet]),
    ("max", &[RuleName::CellIs]),
    ("min", &[RuleName::CellIs]),
    ("operator", &[RuleName::CellIs]),
    ("orEqual", AVERAGES),
    ("percent", RANKS),
    ("period", &[RuleName::TimePeriod]),
    ("points", VISUAL),
    ("rank", RANKS),
    ("reverse", &[RuleName::IconSet]),
    ("showValue", &[RuleName::DataBar, RuleName::IconSet]),
    ("stdDev", AVERAGES),
    ("stopIfTrue", STYLED),
    ("style", STYLED),
    ("text", TEXTS),
    ("value", &[RuleName::CellIs]),
];

/// The hints of the `style` and the `stopIfTrue` of a rule that draws its own
/// look, in place of the 17 rules that take them.
pub(super) const INSTEAD: [(&str, &str); 2] = [
    ("stopIfTrue", "every rule but colorScale, dataBar, iconSet"),
    ("style", "every rule but colorScale, dataBar, iconSet"),
];
