//! Reads the rules of the lists of an `extLst` as the part is scanned: at
//! `extLst` > `ext` of a `uri` > `x14:` list > `x14:` rule > `xm:sqref`.

use super::ExtList;
use crate::sheet::edit::name::{is_main, is_x14, is_xm};
use crate::sheet::edit::sqref_reader::SqrefReader;
use crate::sheet::edit::tag::attribute;
use crate::sheet::rule_ranges::RuleRanges;
use std::io::BufRead;
use xlsx_graft_xml::XmlStreamReader;
use xlsx_graft_xml::events::BytesStart;

/// What is read of the lists of one kind.
#[derive(Debug)]
pub(in crate::sheet::edit) struct ExtListScan {
    pub(in crate::sheet::edit) of: ExtList,
    pub(in crate::sheet::edit) rules: RuleRanges,
    /// Whether an `ext` of the kind has an element besides the list.
    pub(in crate::sheet::edit) others: bool,
}

/// What is read of the `extLst`s, and where the scan is in one.
#[derive(Debug, Default)]
pub(in crate::sheet::edit) struct ExtLstScan {
    /// How many child elements the `extLst`s have.
    pub(in crate::sheet::edit) exts: usize,
    pub(in crate::sheet::edit) lists: Vec<ExtListScan>,
    in_ext_lst: bool,
    /// The position in `lists` of the kind of the `ext` being read.
    current: Option<usize>,
    in_list: bool,
    in_item: bool,
    in_sqref: bool,
    sqref: SqrefReader,
}

impl ExtLstScan {
    /// A scan of the lists of the kinds `of`.
    pub(in crate::sheet::edit) fn new(of: &[ExtList]) -> Self {
        let lists = of.iter().map(|&of| ExtListScan {
            of,
            rules: RuleRanges::default(),
            others: false,
        });
        Self {
            lists: lists.collect(),
            ..Self::default()
        }
    }

    /// The element `start` starts at `depth` (1 for a child of the root);
    /// `opened` is whether it has an end tag.
    pub(in crate::sheet::edit) fn enter<R: BufRead>(
        &mut self,
        reader: &XmlStreamReader<R>,
        depth: usize,
        start: &BytesStart<'_>,
        opened: bool,
    ) {
        let name = reader.resolve_element(start.name());
        let current = self.current.and_then(|at| self.lists.get_mut(at));
        match depth {
            1 => self.in_ext_lst = opened && is_main(&name, "extLst"),
            2 if self.in_ext_lst => {
                self.exts += 1;
                let uri = attribute(start, "uri").filter(|_| is_main(&name, "ext"));
                let found = self
                    .lists
                    .iter()
                    .position(|list| uri.as_deref() == Some(list.of.uri));
                self.current = found.filter(|_| opened);
            }
            3 => {
                if let Some(list) = current {
                    let is_list = is_x14(&name, list.of.list);
                    list.others |= !is_list;
                    self.in_list = is_list && opened;
                }
            }
            4 if self.in_list => {
                if let Some(list) = current.filter(|list| is_x14(&name, list.of.item)) {
                    if opened {
                        self.in_item = true;
                    } else {
                        self.sqref.finish(&mut list.rules);
                    }
                }
            }
            5 if self.in_item => self.in_sqref = opened && is_xm(&name, "sqref"),
            _ => {}
        }
    }

    /// Takes text with `depth` elements open, the root included (6 in an
    /// `xm:sqref`, whose text is read).
    pub(in crate::sheet::edit) fn text(&mut self, depth: usize, text: &str) {
        let list = self.current.and_then(|at| self.lists.get_mut(at));
        if let Some(list) = list.filter(|_| self.in_sqref && depth == 6) {
            self.sqref.text(text, &mut list.rules);
        }
    }

    /// The element that started at `depth` ends.
    pub(in crate::sheet::edit) fn leave(&mut self, depth: usize) {
        let list = self.current.and_then(|at| self.lists.get_mut(at));
        // The flags of the other depths are set anew by each element there.
        match depth {
            2 => self.current = None,
            4 if self.in_item => {
                self.in_item = false;
                list.into_iter()
                    .for_each(|list| self.sqref.finish(&mut list.rules));
            }
            5 => {
                self.in_sqref = false;
                list.into_iter()
                    .for_each(|list| self.sqref.end_range(&mut list.rules));
            }
            _ => {}
        }
    }
}
