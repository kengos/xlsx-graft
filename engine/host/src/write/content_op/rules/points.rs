//! The `points` of a `conditionalFormat` op: the thresholds of a color scale,
//! a data bar and an icon set, each a type, a value and, for a color scale, a
//! color. The number of points a rule takes is `points_count`.

use super::bound::{self, Bound};
use super::not_for_type;
use crate::write::fields::{Object, OpFault};
use crate::write::style_op::color;
use serde_json::Value;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::Color;

/// The keys a point takes.
pub(in crate::write) const POINT_KEYS: &[&str] = &["type", "value", "color"];

/// What a point is the threshold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum PointKind {
    Min,
    Max,
    Number,
    Percent,
    Percentile,
    Formula,
}

/// The names of the types of a point and of the icon sets.
#[cfg(test)]
pub(super) fn names() -> (Vec<&'static str>, Vec<&'static str>) {
    let types = POINT_TYPES.iter().map(|(name, _)| *name).collect();
    (types, ICON_SETS.iter().map(|(name, _)| *name).collect())
}

/// Every type a point of a color scale or a data bar may have.
const POINT_TYPES: [(&str, PointKind); 6] = [
    ("min", PointKind::Min),
    ("max", PointKind::Max),
    ("number", PointKind::Number),
    ("percent", PointKind::Percent),
    ("percentile", PointKind::Percentile),
    ("formula", PointKind::Formula),
];

/// The types a point of an icon set may have.
const ICON_POINT_TYPES: [(&str, PointKind); 4] = [
    ("number", PointKind::Number),
    ("percent", PointKind::Percent),
    ("percentile", PointKind::Percentile),
    ("formula", PointKind::Formula),
];

/// The types that take a `value`, as the hint of a `value` a point of the
/// type `min` or `max` has.
const WITH_VALUE: &str = "number, percent, percentile, formula";

/// A point: its type, its value (none for `min` and `max`) and its color
/// (only a point of a color scale has one).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::write) struct Point {
    pub(in crate::write) kind: PointKind,
    pub(in crate::write) value: Option<Bound>,
    pub(in crate::write) color: Option<Color>,
}

/// The icon sets of ECMA-376-1:2016 `ST_IconSetType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum IconSetType {
    Arrows3,
    Arrows3Gray,
    Flags3,
    TrafficLights3,
    TrafficLights3Rimmed,
    Signs3,
    Symbols3,
    Symbols3Plain,
    Arrows4,
    Arrows4Gray,
    RedToBlack4,
    Rating4,
    TrafficLights4,
    Arrows5,
    Arrows5Gray,
    Rating5,
    Quarters5,
}

/// The icon sets by their names.
pub(super) const ICON_SETS: [(&str, IconSetType); 17] = [
    ("3Arrows", IconSetType::Arrows3),
    ("3ArrowsGray", IconSetType::Arrows3Gray),
    ("3Flags", IconSetType::Flags3),
    ("3TrafficLights1", IconSetType::TrafficLights3),
    ("3TrafficLights2", IconSetType::TrafficLights3Rimmed),
    ("3Signs", IconSetType::Signs3),
    ("3Symbols", IconSetType::Symbols3),
    ("3Symbols2", IconSetType::Symbols3Plain),
    ("4Arrows", IconSetType::Arrows4),
    ("4ArrowsGray", IconSetType::Arrows4Gray),
    ("4RedToBlack", IconSetType::RedToBlack4),
    ("4Rating", IconSetType::Rating4),
    ("4TrafficLights", IconSetType::TrafficLights4),
    ("5Arrows", IconSetType::Arrows5),
    ("5ArrowsGray", IconSetType::Arrows5Gray),
    ("5Rating", IconSetType::Rating5),
    ("5Quarters", IconSetType::Quarters5),
];

impl IconSetType {
    /// The number of icons of the set, which is the number of its points.
    pub(super) fn icons(self) -> usize {
        match self {
            Self::Arrows3
            | Self::Arrows3Gray
            | Self::Flags3
            | Self::TrafficLights3
            | Self::TrafficLights3Rimmed
            | Self::Signs3
            | Self::Symbols3
            | Self::Symbols3Plain => 3,
            Self::Arrows4
            | Self::Arrows4Gray
            | Self::RedToBlack4
            | Self::Rating4
            | Self::TrafficLights4 => 4,
            Self::Arrows5 | Self::Arrows5Gray | Self::Rating5 | Self::Quarters5 => 5,
        }
    }
}

/// Which rule the points are of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    ColorScale,
    DataBar,
    IconSet,
}

/// The `points` of a color scale: 2 or 3, each with a color.
pub(super) fn color_scale(root: &Object<'_>) -> Result<Vec<Point>, OpFault> {
    let items = root.need("points", root.array("points")?)?;
    if ![2, 3].contains(&items.len()) {
        return Err(count(root, "2 or 3"));
    }
    all(root, items, Role::ColorScale)
}

/// The `points` of a data bar, if it has them: 2, which the bar's lowest and
/// highest value are at, each without a color.
pub(super) fn data_bar(root: &Object<'_>) -> Result<Option<[Point; 2]>, OpFault> {
    let Some(items) = root.array("points")? else {
        return Ok(None);
    };
    let [first, second] = items.as_slice() else {
        return Err(count(root, "2"));
    };
    Ok(Some([
        point(root, 0, first, Role::DataBar)?,
        point(root, 1, second, Role::DataBar)?,
    ]))
}

/// The `points` of the icon set `set`: as many as it has icons.
pub(super) fn icon_set(root: &Object<'_>, set: IconSetType) -> Result<Vec<Point>, OpFault> {
    let items = root.need("points", root.array("points")?)?;
    if items.len() != set.icons() {
        return Err(count(root, &set.icons().to_string()));
    }
    all(root, items, Role::IconSet)
}

/// The `points_count` fault of the points of `root`.
fn count(root: &Object<'_>, hint: &str) -> OpFault {
    OpFault::at(OpReason::PointsCount, &root.child("points"), hint)
}

/// Each of `items`, the `points` of `root`, as a point of the rule `role`.
fn all(root: &Object<'_>, items: &[Value], role: Role) -> Result<Vec<Point>, OpFault> {
    let mut points = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        points.push(point(root, index, item, role)?);
    }
    Ok(points)
}

/// The point `item`, the element `index` of the `points` of `root`.
fn point(root: &Object<'_>, index: usize, item: &Value, role: Role) -> Result<Point, OpFault> {
    let object = root.element("points", index, item)?;
    object.only(POINT_KEYS)?;
    let types: &[(&str, PointKind)] = match role {
        Role::IconSet => &ICON_POINT_TYPES,
        _ => &POINT_TYPES,
    };
    let kind = object.need("type", object.enumerated("type", types)?)?;
    let value = value(&object, kind)?;
    let paint = match role {
        Role::ColorScale => Some(object.need("color", color::read(&object, "color")?)?),
        _ if object.get("color").is_some() => {
            return Err(not_for_type(&object, "color", "colorScale"));
        }
        _ => None,
    };
    Ok(Point {
        kind,
        value,
        color: paint,
    })
}

/// The value of a point of the type `kind`: none for `min` and `max`, and
/// needed, in the form its type takes, for the others.
fn value(object: &Object<'_>, kind: PointKind) -> Result<Option<Bound>, OpFault> {
    let form = match kind {
        PointKind::Min | PointKind::Max => {
            return match object.get("value") {
                Some(_) => Err(not_for_type(object, "value", WITH_VALUE)),
                None => Ok(None),
            };
        }
        PointKind::Number => &bound::POINT_NUMBER,
        PointKind::Percent | PointKind::Percentile => &bound::POINT_PERCENT,
        PointKind::Formula => &bound::POINT_FORMULA,
    };
    object.need("value", object.get("value"))?;
    Ok(Some(
        object.need("value", bound::read(object, "value", form)?)?,
    ))
}
