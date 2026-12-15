//! [`WriteSetup`]: what a write session runs under besides its ops, read
//! from the host's policy, so that every host (the C ABI, the CLI) makes the
//! [`WriteRequest`] of a session the same way.
//!
//! The salt source and the limits are placeholders for now: the salt is 16
//! zero bytes and the limits are [`WriteLimits::default`] whatever the
//! policy says. A later change replaces `salt` with the operating system's
//! random source and `limits` with the limits the policy gives; what
//! [`WriteSetup::read`] and [`WriteSetup::request`] take and return does not
//! change with it.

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

/// Placeholder for the operating system's random source: 16 zero bytes.
fn salt() -> io::Result<[u8; 16]> {
    Ok([0; 16])
}

/// Placeholder for the limits the policy gives: the defaults.
fn limits(_policy: &Policy) -> WriteLimits {
    WriteLimits::default()
}

#[cfg(test)]
mod tests;
