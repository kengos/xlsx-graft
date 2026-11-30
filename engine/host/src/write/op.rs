//! The ops of a session, read from their JSON: [`read`] finds the op's name,
//! and [`create`], [`open`] and [`save`] read the keys each takes.
//!
//! After `op` is read and its name is taken, a key the op does not take is
//! reported first, the first in byte order of the key names; then each key
//! the op takes, in the order the engine checks them (not the order the line
//! writes them): whether it is there, its type, its range.

use super::fields::{Object, OpFault};
use crate::walk::camel_case;
use serde_json::Value;
use xlsx_graft_cell::DateTime;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::blank::{DefaultFont, DefaultFontError, Defaults};

/// What the `font` of `default` says about a name that is refused.
const NAME_RANGE: &str = "a name of one or more characters XML 1.0 can hold";

/// The form of a date of `properties`.
const DATE_FORM: &str = "YYYY-MM-DDThh:mm:ssZ";

/// A line read as an op of which only the name is known.
pub(super) struct Raw {
    /// What `op` says: `create`, `open`, `save` or a name the engine does
    /// not take.
    pub(super) name: String,
    /// The whole line, which the keys of the op are read from.
    pub(super) value: Value,
}

/// The dates `save` gives the workbook, each when the op says it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Properties {
    /// `created`, taken as UTC.
    pub(super) created: Option<DateTime>,
    /// `modified`, taken as UTC.
    pub(super) modified: Option<DateTime>,
}

/// The op the JSON `bytes` hold, its name read: `malformed` when it is not
/// JSON, `not_object` when it is not an object, and `required` or
/// `wrong_type` for the `op` key.
pub(super) fn read(bytes: &[u8]) -> Result<Raw, OpFault> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| {
        let at = format!("column {}", error.column());
        OpFault::bare(OpReason::Malformed, &at)
    })?;
    let root = Object::root(&value)?;
    let name = root.need("op", root.string("op")?)?.to_owned();
    Ok(Raw { name, value })
}

/// The name `bytes` write for their op, or empty when they are not a JSON
/// object whose `op` is a string.
pub(super) fn name(bytes: &[u8]) -> String {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|value| value.get("op")?.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The fault of an op whose name the engine does not take. The hint is the
/// op it is likely meant to be, when its name is one of the ops `valid` at
/// its position written in snake_case, and empty otherwise: it is never the
/// name as written, which is in `/op` of the line.
pub(super) fn unknown(raw: &Raw, valid: &[&str]) -> OpFault {
    let hint = camel_case(&raw.name).filter(|camel| valid.contains(&camel.as_str()));
    OpFault::at(OpReason::UnknownValue, "/op", hint.as_deref().unwrap_or(""))
}

/// The keys of `create`: the defaults of the built-in workbook and the rules.
pub(super) fn create(raw: &Raw) -> Result<(Defaults, Option<Value>), OpFault> {
    let root = Object::root(&raw.value)?;
    root.only(&["op", "default", "rules"])?;
    let defaults = match root.object("default")? {
        Some(object) => defaults(&object)?,
        None => Defaults::default(),
    };
    Ok((defaults, root.get("rules").cloned()))
}

/// The keys of `open`: the rules.
pub(super) fn open(raw: &Raw) -> Result<Option<Value>, OpFault> {
    let root = Object::root(&raw.value)?;
    root.only(&["op", "rules"])?;
    Ok(root.get("rules").cloned())
}

/// The keys of `save`: the dates. `opened` says the workbook was opened
/// rather than created, whose `created` date is kept: `created_on_open` when
/// `save` gives it.
pub(super) fn save(raw: &Raw, opened: bool) -> Result<Properties, OpFault> {
    let root = Object::root(&raw.value)?;
    root.only(&["op", "properties"])?;
    match root.object("properties")? {
        Some(object) => properties(&object, opened),
        None => Ok(Properties::default()),
    }
}

fn defaults(object: &Object<'_>) -> Result<Defaults, OpFault> {
    object.only(&["font", "rowHeight"])?;
    let font = match object.object("font")? {
        Some(font) => Some(self::font(&font)?),
        None => None,
    };
    let height = object.number("rowHeight")?;
    Defaults::new(font, height)
        .map_err(|_| OpFault::at(OpReason::OutOfRange, &object.child("rowHeight"), "0 to 409"))
}

fn font(object: &Object<'_>) -> Result<DefaultFont, OpFault> {
    object.only(&["name", "size"])?;
    let name = object.need("name", object.string("name")?)?;
    let size = object.need("size", object.number("size")?)?;
    DefaultFont::new(name, size).map_err(|error| {
        let (key, hint) = if matches!(error, DefaultFontError::Name { .. }) {
            ("name", NAME_RANGE)
        } else {
            ("size", "1 to 409")
        };
        OpFault::at(OpReason::OutOfRange, &object.child(key), hint)
    })
}

fn properties(object: &Object<'_>, opened: bool) -> Result<Properties, OpFault> {
    object.only(&["created", "modified"])?;
    if opened && object.get("created").is_some() {
        let pointer = object.child("created");
        return Err(OpFault::at(OpReason::CreatedOnOpen, &pointer, ""));
    }
    Ok(Properties {
        created: date(object, "created")?,
        modified: date(object, "modified")?,
    })
}

/// The date `key` holds, if it is there: `YYYY-MM-DDThh:mm:ssZ`, and
/// nothing else.
fn date(object: &Object<'_>, key: &str) -> Result<Option<DateTime>, OpFault> {
    match object.string(key)? {
        None => Ok(None),
        Some(text) => form(text)
            .map(Some)
            .ok_or_else(|| OpFault::at(OpReason::NotDate, &object.child(key), DATE_FORM)),
    }
}

/// The date and time of `YYYY-MM-DDThh:mm:ssZ`. The text before the `Z` must
/// be 19 bytes. `DateTime::from_iso` reads the date and time with a `T` at
/// byte 10, so the 8 bytes after it can only be `hh:mm:ss`: the length alone
/// refuses the other forms it takes (`hh:mm`, a fraction of a second).
fn form(text: &str) -> Option<DateTime> {
    let body = text.strip_suffix('Z')?;
    (body.len() == 19)
        .then(|| DateTime::from_iso(body).ok())
        .flatten()
}

#[cfg(test)]
mod tests;
