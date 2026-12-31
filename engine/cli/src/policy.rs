//! The policy file that `verify` and `write` take: its bytes, or the failure
//! the result says when the file cannot be read.

use std::path::Path;
use xlsx_graft_host::{Failure, read_setting};

/// The bytes of the policy file `path` names, `None` without one.
///
/// # Errors
///
/// The [`Failure`] of a file that cannot be read.
pub(crate) fn read(path: Option<&Path>) -> Result<Option<Vec<u8>>, Failure> {
    path.map(|path| {
        read_setting(path).map_err(|error| {
            Failure::io_quoting(&path.to_string_lossy(), |path| {
                format!("the policy {path} could not be read: {error}")
            })
        })
    })
    .transpose()
}
