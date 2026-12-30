//! The source of a `list` data validation: the `values` it lists, or a
//! `formula` that gives them. A value is one value of the dropdown, so it is
//! not empty and holds no comma, and the values joined by commas are at most
//! 255 UTF-16 code units, the most Excel stores in a list.

use super::super::not_for_type;
use crate::write::content_op::text;
use crate::write::fields::{Object, OpFault};
use xlsx_graft_diagnostics::OpReason;

/// The most UTF-16 code units of the values joined by commas.
const MOST: usize = 255;

/// Where the values of a list come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::write) enum ListSource {
    /// The values the op lists.
    Values(Vec<String>),
    /// A formula that gives the values, such as a range.
    Formula(String),
}

/// The source of the list `root` holds: the `values` or the `formula`, one of
/// them.
pub(super) fn source(root: &Object<'_>) -> Result<ListSource, OpFault> {
    if root.get("values").is_some() && root.get("formula").is_some() {
        return Err(not_for_type(root, "values", "formula"));
    }
    if root.get("formula").is_some() {
        return Ok(ListSource::Formula(text(root, "formula")?.to_owned()));
    }
    values(root).map(ListSource::Values)
}

/// The `values` of `root`, which are needed: one or more strings.
fn values(root: &Object<'_>) -> Result<Vec<String>, OpFault> {
    let items = root.need("values", root.array("values")?)?;
    let at = root.child("values");
    if items.is_empty() {
        return Err(OpFault::at(OpReason::OutOfRange, &at, "1 or more values"));
    }
    let mut values = Vec::with_capacity(items.len());
    let mut units = items.len() - 1;
    for (index, item) in items.iter().enumerate() {
        let place = format!("{at}/{index}");
        let value = item
            .as_str()
            .ok_or_else(|| OpFault::at(OpReason::WrongType, &place, "a string"))?;
        if value.is_empty() {
            return Err(OpFault::at(OpReason::ListValueEmpty, &place, ""));
        }
        if value.contains(',') {
            return Err(OpFault::at(OpReason::ListValueComma, &place, ""));
        }
        units = units.saturating_add(value.encode_utf16().count());
        values.push(value.to_owned());
    }
    if units > MOST {
        let too_long = OpFault::at(OpReason::ListTooLong, &at, "");
        return Err(too_long.with_max(u64::try_from(MOST).ok()));
    }
    Ok(values)
}
