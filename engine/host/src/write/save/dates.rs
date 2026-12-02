//! The dates of a `save` and the refusals the engine gives them.

use super::super::op::Properties;
use super::super::stop::Stop;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::core_properties::{CoreDates, set_core_dates};
use xlsx_graft_write::{PackageEdit, WriteError, WriteLimits};

/// The place in the `save` op that holds the dates.
const PROPERTIES: &str = "/properties";

/// Gives `edit` the dates `properties` say; the error when the engine
/// refuses them.
pub(super) fn set_dates<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    properties: Properties,
    limits: &WriteLimits,
) -> Option<WriteError> {
    dates(properties).and_then(|dates| set_core_dates(edit, &dates, limits).err())
}

/// The dates to write: `created` and `modified`, each standing for the other
/// when `properties` gives one only. `None` when it gives none.
///
/// `CoreDates::new` refuses only a date with a millisecond. The `save` op
/// reads each date as `YYYY-MM-DDThh:mm:ssZ` and nothing else (19 bytes
/// before the `Z`, with no fraction of a second), so every date it gives has
/// a millisecond of 0 and `CoreDates::new` always accepts it: `.ok()` turns
/// no possible error into `None`.
fn dates(properties: Properties) -> Option<CoreDates> {
    let created = properties.created.or(properties.modified);
    let modified = properties.modified.or(properties.created);
    created
        .zip(modified)
        .and_then(|(created, modified)| CoreDates::new(created, modified).ok())
}

/// What the engine's refusal `error` of the dates means for the session:
/// the workbook refuses them, or the engine failed.
pub(super) fn refusal(error: WriteError, line: u64) -> Stop {
    match error {
        WriteError::CorePropertiesExternal { target } => Stop::Refused {
            line,
            op: String::from("save"),
            pointer: String::from(PROPERTIES),
            reason: OpRefusal::CorePropertiesExternal,
            hint: target,
            max: None,
        },
        WriteError::RelationshipsUnknown { name } => Stop::Refused {
            line,
            op: String::from("save"),
            pointer: String::from(PROPERTIES),
            reason: OpRefusal::RelationshipsUnknown,
            hint: name,
            max: None,
        },
        other => Stop::from(other),
    }
}
