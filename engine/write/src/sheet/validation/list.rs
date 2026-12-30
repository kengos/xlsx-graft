//! The formula of a list whose values are given: the values in one quoted
//! text with a `,` between two.

use super::DataValidationError;

/// The most UTF-16 code units of the values and the commas between them: the
/// most Excel takes.
const LIMIT: usize = 255;

/// The formula `"a,b"` of the list of `values`, a `"` of a value written
/// twice.
///
/// # Errors
///
/// [`DataValidationError::ListEmpty`]; then
/// [`DataValidationError::ListValueEmpty`] or
/// [`DataValidationError::ListValueComma`] for the first value that is empty
/// or holds a `,`; then [`DataValidationError::ListTooLong`].
pub(super) fn formula(values: &[String]) -> Result<String, DataValidationError> {
    if values.is_empty() {
        return Err(DataValidationError::ListEmpty);
    }
    for (index, value) in values.iter().enumerate() {
        if value.is_empty() {
            return Err(DataValidationError::ListValueEmpty { index });
        }
        if value.contains(',') {
            return Err(DataValidationError::ListValueComma { index });
        }
    }
    let joined = values.join(",");
    let units = joined.encode_utf16().count();
    if units > LIMIT {
        return Err(DataValidationError::ListTooLong {
            units,
            limit: LIMIT,
        });
    }
    Ok(format!("\"{}\"", joined.replace('"', "\"\"")))
}
