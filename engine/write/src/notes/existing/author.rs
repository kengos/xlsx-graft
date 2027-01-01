//! [`Author`]: whether the text of an `author` starts with `tc=`, which is how
//! Excel marks the author of the text it keeps for a comment with replies.

use crate::entity::resolve;
use crate::notes::is_thread_author;
use xlsx_graft_cell::unescaped;
use xlsx_graft_xml::events::Event;

/// The characters the `tc=` of [`is_thread_author`] takes at most, each written `_xHHHH_`.
const ESCAPED: usize = 21;

/// The start of the text of an `author`.
#[derive(Debug, Default)]
pub(super) struct Author(String);

impl Author {
    /// Takes `event`, which is in the `author`.
    pub(super) fn push(&mut self, event: &Event<'_>) {
        let missing = ESCAPED.saturating_sub(self.0.chars().count());
        let mut take = |text: &str| self.0.extend(text.chars().take(missing));
        match event {
            Event::Text(text) => take(&text.xml10_content()),
            Event::CData(data) => take(&data.xml10_content()),
            Event::GeneralRef(reference) => take(&resolve(reference)),
            _ => {}
        }
    }

    /// Whether it is the author of a comment with replies.
    pub(super) fn is_thread(&self) -> bool {
        is_thread_author(&unescaped(&self.0))
    }
}
