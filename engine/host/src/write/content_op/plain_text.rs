//! The text that an op puts in an attribute Excel limits: how long it is, and
//! that it holds no control character.

use crate::write::fields::OpFault;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_xml::is_xml_char;

/// Whether `c` is a control character, or one that no XML holds.
pub(super) fn is_control(c: char) -> bool {
    c.is_control() || !is_xml_char(c)
}

/// Checks that `text`, the value at `pointer`, has 1 to `most` UTF-16 code
/// units.
///
/// # Errors
///
/// `out_of_range`.
pub(super) fn check_length(text: &str, most: usize, pointer: &str) -> Result<(), OpFault> {
    if (1..=most).contains(&text.encode_utf16().count()) {
        return Ok(());
    }
    let hint = format!("1 to {most} UTF-16 code units");
    Err(OpFault::at(OpReason::OutOfRange, pointer, &hint))
}

/// Checks that `text`, the value at `pointer`, has 1 to `most` UTF-16 code
/// units, then that none of them is a control character.
///
/// # Errors
///
/// `out_of_range`.
pub(super) fn check_plain(text: &str, most: usize, pointer: &str) -> Result<(), OpFault> {
    check_length(text, most, pointer)?;
    if text.contains(is_control) {
        let hint = "no control characters";
        return Err(OpFault::at(OpReason::OutOfRange, pointer, hint));
    }
    Ok(())
}
