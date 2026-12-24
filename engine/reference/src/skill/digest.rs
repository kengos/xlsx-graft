//! The digest and size of one skill file's bytes.

use sha2::{Digest as _, Sha256};
use std::fmt::Write as _;

/// The digest and size of one skill file's bytes.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Digest {
    /// `sha256:` and 64 lowercase hex digits.
    pub(super) value: String,
    /// The number of bytes of the skill file.
    pub(super) size: usize,
}

/// The SHA-256 digest of one skill file's bytes, `bytes`, and the length of
/// `bytes` in bytes.
pub(super) fn of(bytes: &[u8]) -> Digest {
    let mut value = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        // Writing to a `String` cannot fail.
        let _ = write!(value, "{byte:02x}");
    }
    Digest {
        value,
        size: bytes.len(),
    }
}

#[cfg(test)]
mod tests;
