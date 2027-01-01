//! The text that an op puts in an attribute Excel limits: how long it is, and
//! that it holds no control character.

use crate::write::fields::OpFault;
use std::ops::RangeInclusive;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_xml::is_xml_char;

/// Whether `c` is a control character, or one that no XML holds.
pub(super) fn is_control(c: char) -> bool {
    c.is_control() || !is_xml_char(c)
}

/// Checks that `text`, the value at `pointer`, has as many UTF-16 code units as
/// `units` says.
///
/// # Errors
///
/// `out_of_range`.
pub(super) fn check_length(
    text: &str,
    units: RangeInclusive<usize>,
    pointer: &str,
) -> Result<(), OpFault> {
    if units.contains(&text.encode_utf16().count()) {
        return Ok(());
    }
    let hint = format!("{} to {} UTF-16 code units", units.start(), units.end());
    Err(OpFault::at(OpReason::OutOfRange, pointer, &hint))
}

/// Checks that `text`, the value at `pointer`, has as many UTF-16 code units as
/// `units` says, then that none of them is a control character.
///
/// # Errors
///
/// `out_of_range`.
pub(super) fn check_plain(
    text: &str,
    units: RangeInclusive<usize>,
    pointer: &str,
) -> Result<(), OpFault> {
    check_length(text, units, pointer)?;
    if text.contains(is_control) {
        let hint = "no control characters";
        return Err(OpFault::at(OpReason::OutOfRange, pointer, hint));
    }
    Ok(())
}
