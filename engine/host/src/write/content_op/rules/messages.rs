//! The `prompt` and the `alert` of a `dataValidation` op: the message Excel
//! shows when a cell of the range is selected, and the one it shows when a
//! value is refused.

use super::{limited, not_for_type};
use crate::write::fields::{Object, OpFault};

/// The keys the `prompt` of a `dataValidation` op takes.
pub(in crate::write) const PROMPT_KEYS: &[&str] = &["title", "message"];

/// The keys the `alert` of a `dataValidation` op takes.
pub(in crate::write) const ALERT_KEYS: &[&str] = &["show", "style", "title", "message"];

/// The most UTF-16 code units of a title.
const TITLE: usize = 32;

/// The most UTF-16 code units of the message of a prompt.
const PROMPT_MESSAGE: usize = 255;

/// The most UTF-16 code units of the message of an alert.
const ALERT_MESSAGE: usize = 224;

/// The message shown when a cell of the range is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::write) struct Prompt {
    pub(in crate::write) title: Option<String>,
    pub(in crate::write) message: String,
}

/// What Excel does with a value the rule refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) enum AlertStyle {
    Stop,
    Warning,
    Information,
}

/// The names of the styles of an alert.
#[cfg(test)]
pub(super) fn style_names() -> Vec<&'static str> {
    STYLES.iter().map(|(name, _)| *name).collect()
}

/// The styles of an alert by their names.
const STYLES: [(&str, AlertStyle); 3] = [
    ("stop", AlertStyle::Stop),
    ("warning", AlertStyle::Warning),
    ("information", AlertStyle::Information),
];

/// The alert shown when a value is refused, or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::write) enum Alert {
    /// No alert: a value the rule refuses is accepted.
    Hidden,
    /// An alert with its style, title and message.
    Shown {
        style: AlertStyle,
        title: Option<String>,
        message: Option<String>,
    },
}

/// The `prompt` of `root`, if it has one: the `title` is 1 to 32 code units
/// and the `message`, which is needed, 1 to 255.
pub(super) fn prompt(root: &Object<'_>) -> Result<Option<Prompt>, OpFault> {
    let Some(object) = root.object("prompt")? else {
        return Ok(None);
    };
    object.only(PROMPT_KEYS)?;
    let title = limited(&object, "title", TITLE)?;
    let message = object.need("message", limited(&object, "message", PROMPT_MESSAGE)?)?;
    Ok(Some(Prompt { title, message }))
}

/// The `alert` of `root`: Excel's stop alert when the op has none. With
/// `show: false`, the `style`, the `title` and the `message` are not taken.
pub(super) fn alert(root: &Object<'_>) -> Result<Alert, OpFault> {
    let shown = Alert::Shown {
        style: AlertStyle::Stop,
        title: None,
        message: None,
    };
    let Some(object) = root.object("alert")? else {
        return Ok(shown);
    };
    object.only(ALERT_KEYS)?;
    if !object.boolean("show")?.unwrap_or(true) {
        let kept = ["message", "style", "title"];
        return match kept.into_iter().find(|key| object.get(key).is_some()) {
            Some(key) => Err(not_for_type(&object, key, "show")),
            None => Ok(Alert::Hidden),
        };
    }
    Ok(Alert::Shown {
        style: object
            .enumerated("style", &STYLES)?
            .unwrap_or(AlertStyle::Stop),
        title: limited(&object, "title", TITLE)?,
        message: limited(&object, "message", ALERT_MESSAGE)?,
    })
}
