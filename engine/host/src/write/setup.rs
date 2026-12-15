//! [`WriteSetup`]: what a write session runs under besides its ops, read
//! from the host's policy, so that every host (the C ABI, the CLI) makes the
//! [`WriteRequest`] of a session the same way.
//!
//! The salt comes from the operating system's random source, and the limits
//! are the ones the policy gives: `maxOpsLineBytes`, `partSpillBytes` and the
//! XML limits (`maxXml*`) verify reads under.

use super::{WriteLimits, WriteReport, WriteRequest};
use crate::input::Input;
use crate::policy::Policy;
use crate::report::FailOn;
use std::io::{self, BufRead};

/// What a write session runs under besides its ops: the policy, the limits
/// it gives, and the source of the salt of a sheet protection's password.
#[derive(Debug)]
pub struct WriteSetup {
    policy: Policy,
    limits: WriteLimits,
    salt: fn() -> io::Result<[u8; 16]>,
}

impl WriteSetup {
    /// Reads the policy `policy`.
    ///
    /// # Errors
    ///
    /// The result of the session when the policy is not valid: its
    /// `policy_invalid` diagnostics, never `ok`. The session reads no op then.
    pub fn read(policy: Input<'_>) -> Result<Self, Box<WriteReport>> {
        let policy = Policy::read(policy)
            .map_err(|records| Box::new(WriteReport::refused(records, FailOn::default())))?;
        Ok(Self {
            limits: limits(&policy),
            salt,
            policy,
        })
    }

    /// The request of a session that reads the ops from `ops`.
    pub fn request<'a>(&'a mut self, ops: &'a mut dyn BufRead) -> WriteRequest<'a> {
        WriteRequest {
            ops,
            policy: &self.policy,
            limits: self.limits,
            salt: &mut self.salt,
        }
    }
}

/// The 16 bytes of a salt, from the operating system's random source.
fn salt() -> io::Result<[u8; 16]> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes)
}

/// The limits the policy gives a write session: `maxOpsLineBytes`,
/// `partSpillBytes`, and the XML limits verify reads under (`maxXml*`).
fn limits(policy: &Policy) -> WriteLimits {
    let limits = policy.limits();
    WriteLimits {
        max_line_bytes: limits.write.max_ops_line_bytes.value,
        edit: xlsx_graft_write::WriteLimits {
            part_spill_bytes: limits.write.part_spill_bytes.value,
            xml: limits.verify.package.xml,
        },
    }
}

#[cfg(test)]
mod tests;
