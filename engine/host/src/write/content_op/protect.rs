//! `protectSheet`: what a protected sheet allows, and its password. The
//! password is hashed here, as the op is read, so a password or a spin count
//! that Excel cannot hold is an `op_invalid`.

use super::super::fields::{Object, OpFault};
use super::{ContentFault, ContentOp};
use std::io;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::{PasswordHash, SheetError, SheetProtection};

/// The spin count of the hash of a password given without one.
const DEFAULT_SPIN_COUNT: u64 = 100_000;

/// The base64 alphabet.
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// What each key of `allow` sets.
type Allow = (&'static str, fn(&mut SheetProtection) -> &mut bool);

/// The keys the `allow` object of a `protectSheet` op takes, and what each sets.
pub(in crate::write) const ALLOW: [Allow; 15] = [
    ("selectLockedCells", |p| &mut p.allow_select_locked_cells),
    ("selectUnlockedCells", |p| {
        &mut p.allow_select_unlocked_cells
    }),
    ("formatCells", |p| &mut p.allow_format_cells),
    ("formatColumns", |p| &mut p.allow_format_columns),
    ("formatRows", |p| &mut p.allow_format_rows),
    ("insertColumns", |p| &mut p.allow_insert_columns),
    ("insertRows", |p| &mut p.allow_insert_rows),
    ("insertHyperlinks", |p| &mut p.allow_insert_hyperlinks),
    ("deleteColumns", |p| &mut p.allow_delete_columns),
    ("deleteRows", |p| &mut p.allow_delete_rows),
    ("sort", |p| &mut p.allow_sort),
    ("autoFilter", |p| &mut p.allow_auto_filter),
    ("pivotTables", |p| &mut p.allow_pivot_tables),
    ("editObjects", |p| &mut p.allow_edit_objects),
    ("editScenarios", |p| &mut p.allow_edit_scenarios),
];

/// The `protectSheet` op `root` is. `salt` gives the 16 bytes of the salt
/// when there is a password and the op gives no `salt`.
///
/// # Errors
///
/// `ContentFault::Op` for an op whose keys or values are not those a
/// `protectSheet` op takes, and `ContentFault::Salt` when `salt` returns an
/// error.
pub(super) fn read(
    root: &Object<'_>,
    salt: &mut dyn FnMut() -> io::Result<[u8; 16]>,
) -> Result<ContentOp, ContentFault> {
    let mut protection = SheetProtection::default();
    if let Some(allow) = root.object("allow")? {
        allow.only(&ALLOW.map(|(key, _)| key))?;
        for (key, field) in ALLOW {
            if let Some(allowed) = allow.boolean(key)? {
                *field(&mut protection) = allowed;
            }
        }
    }
    let (password, text, spin) = (
        root.string("password")?,
        root.string("salt")?,
        root.whole("spinCount")?,
    );
    let Some(password) = password else {
        let given = text.is_some() || spin.is_some();
        return if given {
            Err(OpFault::at(OpReason::Required, "", "password").into())
        } else {
            Ok(ContentOp::Protect(protection))
        };
    };
    let salt = match text {
        Some(text) => decode(text).ok_or_else(|| {
            OpFault::at(OpReason::NotSalt, &root.child("salt"), "16 bytes in base64")
        })?,
        None => salt().map_err(ContentFault::Salt)?,
    };
    let spin = u32::try_from(spin.unwrap_or(DEFAULT_SPIN_COUNT));
    let spin = spin.map_err(|_| spin_fault(root))?;
    let hash = PasswordHash::sha512(password, salt, spin).map_err(|error| match error {
        SheetError::SpinCount { .. } => spin_fault(root),
        _ => OpFault::at(
            OpReason::OutOfRange,
            &root.child("password"),
            "1 to 255 UTF-16 code units",
        ),
    })?;
    protection.password = Some(hash);
    Ok(ContentOp::Protect(protection))
}

/// The fault of a spin count that is not from 1 to 10,000,000.
fn spin_fault(root: &Object<'_>) -> OpFault {
    OpFault::at(
        OpReason::OutOfRange,
        &root.child("spinCount"),
        "1 to 10000000",
    )
}

/// The 16 bytes that the base64 `text` (24 characters with the padding `==`,
/// and the unused bits 0) stands for.
fn decode(text: &str) -> Option<[u8; 16]> {
    let body = text.strip_suffix("==").filter(|body| body.len() == 22)?;
    let (mut bits, mut count) = (0_u32, 0_u32);
    let mut bytes = Vec::with_capacity(16);
    for character in body.bytes() {
        let sextet = BASE64.iter().position(|letter| *letter == character)?;
        bits = (bits << 6) | u32::try_from(sextet).ok()?;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push(u8::try_from(bits >> count).ok()?);
            bits &= (1 << count) - 1;
        }
    }
    let unused_bits_are_zero = bits == 0;
    bytes.try_into().ok().filter(|_| unused_bits_are_zero)
}
