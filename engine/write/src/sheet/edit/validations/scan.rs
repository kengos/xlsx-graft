//! Reads the data validations of a part as it is scanned: the `sqref` of each
//! `dataValidation` of the root's `dataValidations`, and the rules of the x14
//! list in the `extLst`.

use super::EXTENSION;
use crate::sheet::edit::ext_lst::ExtLstScan;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::sqref_reader::SqrefReader;
use crate::sheet::edit::tag::{attribute, prefix_of};
use crate::sheet::rule_ranges::RuleRanges;
use std::io::BufRead;
use xlsx_graft_xml::XmlStreamReader;
use xlsx_graft_xml::events::BytesStart;

/// The data validations read of a part.
#[derive(Debug)]
pub(in crate::sheet::edit) struct RuleScan {
    pub(super) plain: RuleRanges,
    /// Whether the scan is in a `dataValidations` of the root.
    in_plain: bool,
    /// The prefix and `:`, or `""`, of the root's `dataValidations`, when the
    /// part has one.
    pub(super) plain_prefix: Option<String>,
    pub(super) ext_lst: ExtLstScan,
    /// How many elements are open, the root included.
    depth: usize,
}

impl Default for RuleScan {
    fn default() -> Self {
        Self {
            plain: RuleRanges::default(),
            in_plain: false,
            plain_prefix: None,
            ext_lst: ExtLstScan::new(&[EXTENSION]),
            depth: 0,
        }
    }
}

impl RuleScan {
    /// The element `start` starts at `depth` (0 for the root); `opened` is
    /// whether it has an end tag.
    pub(in crate::sheet::edit) fn enter<R: BufRead>(
        &mut self,
        reader: &XmlStreamReader<R>,
        depth: usize,
        start: &BytesStart<'_>,
        opened: bool,
    ) {
        self.depth = depth + usize::from(opened);
        self.ext_lst.enter(reader, depth, start, opened);
        let is = |local| is_main(&reader.resolve_element(start.name()), local);
        match depth {
            1 => {
                let list = is("dataValidations");
                self.in_plain = opened && list;
                if list {
                    self.plain_prefix = Some(prefix_of(start));
                }
            }
            2 if self.in_plain && is("dataValidation") => {
                let mut sqref = SqrefReader::default();
                let text = attribute(start, "sqref").unwrap_or_default();
                sqref.text(&text, &mut self.plain);
                sqref.finish(&mut self.plain);
            }
            _ => {}
        }
    }

    /// Takes text of the part.
    pub(in crate::sheet::edit) fn text(&mut self, text: &str) {
        self.ext_lst.text(self.depth, text);
    }

    /// The element that started at `depth` ends.
    pub(in crate::sheet::edit) fn leave(&mut self, depth: usize) {
        self.depth = depth;
        self.ext_lst.leave(depth);
        if depth == 1 {
            self.in_plain = false;
        }
    }
}
