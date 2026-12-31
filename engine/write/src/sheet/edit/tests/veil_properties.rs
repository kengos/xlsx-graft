//! A property of `SheetEdit::veiled` and of adding a table: a worksheet in
//! which runs of elements, anywhere, are put in markup compatibility elements.
//! What `veiled` says is what a walk over the tree of the worksheet says, and a
//! part that takes a table is one whose filter, merged ranges, last row and
//! `tablePart`s are read as the walk reads them.

use super::wrapped::MC;
use super::{NS, R, SHEET, open, outcome, r};
use crate::sheet::{CellRange, Veiled, WorksheetChild};
use proptest::prelude::*;
use proptest::sample::Index;

/// An element: its start tag without the brackets, and what it holds. One
/// that is `empty` has no end tag.
#[derive(Debug, Clone)]
struct Node {
    start: String,
    children: Vec<Node>,
    empty: bool,
}

fn node(start: &str, children: Vec<Node>) -> Node {
    Node {
        start: start.to_owned(),
        empty: false,
        children,
    }
}

impl Node {
    fn name(&self) -> &str {
        self.start.split(' ').next().unwrap()
    }

    fn is_markup(&self) -> bool {
        self.start.starts_with("mc:")
    }

    /// Writes the element to `out`, and to `starts` where it and each element
    /// in it start, in the order of the text.
    fn write(&self, out: &mut String, starts: &mut Vec<u64>) {
        starts.push(u64::try_from(out.len()).unwrap());
        if self.empty {
            out.push_str(&format!("<{}/>", self.start));
            return;
        }
        out.push_str(&format!("<{}>", self.start));
        for child in &self.children {
            child.write(out, starts);
        }
        out.push_str(&format!("</{}>", self.name()));
    }

    /// The element and each element in it, in the order of the text, each with
    /// the elements around it (as numbers in that order), the outermost first.
    fn walk<'a>(&'a self, around: &[usize], list: &mut Vec<(&'a Node, Vec<usize>)>) {
        let number = list.len();
        list.push((self, around.to_vec()));
        let inner: Vec<usize> = around.iter().copied().chain([number]).collect();
        for child in &self.children {
            child.walk(&inner, list);
        }
    }

    /// The elements of the name `name` in the children of the root of the name
    /// `parent`.
    fn inside(&self, parent: &str, name: &str) -> Vec<&Node> {
        (self.children.iter())
            .filter(|child| child.name() == parent)
            .flat_map(|child| &child.children)
            .filter(|child| child.name() == name)
            .collect()
    }

    /// The value of the attribute `name`.
    fn value(&self, name: &str) -> &str {
        let (_, rest) = self.start.split_once(&format!("{name}=\"")).unwrap();
        rest.split_once('"').unwrap().0
    }

    /// Puts a run of the children of an element, which `path` chooses, in
    /// the markup `shape`.
    fn wrap(&mut self, path: &[Index], (from, to): (Index, Index), shape: u8) {
        if let Some((step, rest)) = path.split_first()
            && !self.children.is_empty()
        {
            let count = self.children.len();
            return self.children[step.index(count)].wrap(rest, (from, to), shape);
        }
        if self.empty {
            return;
        }
        let places = self.children.len() + 1;
        let (one, other) = (from.index(places), to.index(places));
        let run = one.min(other)..one.max(other);
        let choice = |content| node(r#"mc:Choice Requires="x""#, content);
        let taken = |children: &mut Vec<Node>| children.drain(run.clone()).collect::<Vec<_>>();
        let wrapper = match shape {
            0 => {
                let content = taken(&mut self.children);
                node("mc:AlternateContent", vec![choice(content)])
            }
            1 => {
                let fallback = node("mc:Fallback", taken(&mut self.children));
                node("mc:AlternateContent", vec![choice(Vec::new()), fallback])
            }
            2 => node("mc:AlternateContent", taken(&mut self.children)),
            3 => choice(taken(&mut self.children)),
            _ => Node {
                empty: true,
                ..node("mc:AlternateContent", Vec::new())
            },
        };
        self.children.insert(run.start, wrapper);
    }
}

const KINDS: [WorksheetChild; 5] = [
    WorksheetChild::SheetData,
    WorksheetChild::AutoFilter,
    WorksheetChild::SortState,
    WorksheetChild::MergeCells,
    WorksheetChild::TableParts,
];

/// A worksheet with some of the children a table or a filter depends on, in the
/// order of the schema.
fn plain() -> impl Strategy<Value = Node> {
    let some = proptest::bool::weighted(0.7);
    (
        proptest::collection::btree_set(1_u32..50, 0..4),
        proptest::array::uniform5(some),
        0..3_usize,
        0..3_usize,
    )
        .prop_map(
            |(rows, [data, filter, sort, view, controls], merges, parts)| {
                let filter_of = |range: &str| {
                    let column = node(r#"filterColumn colId="0""#, vec![node("filters", vec![])]);
                    node(&format!(r#"autoFilter ref="{range}""#), vec![column])
                };
                let rows = (rows.into_iter())
                    .map(|row| {
                        let cell = node(&format!(r#"c r="A{row}""#), vec![node("f", vec![])]);
                        node(&format!(r#"row r="{row}""#), vec![cell])
                    })
                    .collect();
                let merged = (0..merges)
                    .map(|n| node(&format!(r#"mergeCell ref="H{0}:I{0}""#, n + 1), vec![]))
                    .collect();
                let tables = (0..parts)
                    .map(|n| node(&format!(r#"tablePart r:id="rId{}""#, n + 1), vec![]))
                    .collect();
                let views = node("customSheetView", vec![filter_of("K1:L2")]);
                let children = [
                    (data, node("sheetData", rows)),
                    (filter, filter_of("D1:E9")),
                    (sort, node(r#"sortState ref="D2:E9""#, vec![])),
                    (view, node("customSheetViews", vec![views])),
                    (merges > 0, node("mergeCells", merged)),
                    (controls, node("controls", vec![node("control", vec![])])),
                    (parts > 0, node("tableParts", tables)),
                ];
                let children = children.into_iter().filter(|(has, _)| *has);
                node(
                    &format!(r#"worksheet xmlns="{NS}" xmlns:r="{R}" {MC}"#),
                    children.map(|(_, child)| child).collect(),
                )
            },
        )
}

/// A worksheet of [`plain`] with up to three runs of elements wrapped.
fn worksheet() -> impl Strategy<Value = Node> {
    let path = proptest::collection::vec(any::<Index>(), 0..5);
    let wrap = (path, any::<(Index, Index)>(), 0..5_u8);
    (plain(), proptest::collection::vec(wrap, 0..4)).prop_map(|(mut root, wraps)| {
        for (path, run, shape) in wraps {
            root.wrap(&path, run, shape);
        }
        root
    })
}

/// The first place that veils `kind` in the worksheet `root`, whose elements
/// start at `starts`.
fn veil(root: &Node, starts: &[u64], kind: WorksheetChild) -> Option<Veiled<WorksheetChild>> {
    let mut list = Vec::new();
    root.walk(&[], &mut list);
    let is_kind = |number: usize| list[number].0.name() == kind.local_name();
    let place = (list.iter().enumerate()).find_map(|(number, (element, around))| {
        let around = around.get(1..)?;
        let outermost = around.iter().find(|&&number| list[number].0.is_markup());
        // An element of the kind with nothing but markup around it.
        let within = is_kind(number)
            && !around.is_empty()
            && around.iter().all(|&number| list[number].0.is_markup());
        // Markup in a child of the root that is of the kind, but for a filter
        // and a sort: their start tag alone is read.
        let start_tag = matches!(kind, WorksheetChild::AutoFilter | WorksheetChild::SortState);
        let holding = !start_tag
            && element.is_markup()
            && !element.empty
            && around.first().is_some_and(|&number| is_kind(number));
        match (within, holding) {
            (true, _) => outermost.copied(),
            (_, true) => Some(outermost.copied().unwrap_or(number)),
            _ => None,
        }
    });
    place.map(|number| Veiled {
        kind,
        offset: starts[number],
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_024))]

    #[test]
    fn a_table_is_added_only_where_the_children_of_the_root_say_all(root in worksheet()) {
        let (mut xml, mut starts) = (String::new(), Vec::new());
        root.write(&mut xml, &mut starts);
        let edit = open(&xml);
        let veils = KINDS.map(|kind| veil(&root, &starts, kind));
        for (kind, expected) in KINDS.into_iter().zip(veils) {
            prop_assert_eq!(edit.veiled(&[kind]), expected, "{}", xml);
        }

        let got = outcome(&xml, |edit| edit.add_table_part("rId9".to_owned()));
        let asked = |veiled: &&Veiled<_>| veiled.kind != WorksheetChild::SortState;
        // Two kinds that the same markup veils are named in the order of the
        // text, which is that of `KINDS`.
        let first = veils.iter().flatten().filter(asked).min_by_key(|veiled| veiled.offset);
        if let Some(Veiled { kind, offset }) = first {
            let name = kind.local_name();
            prop_assert_eq!(got, Err(format!(
                "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
            )), "{}", xml);
            return Ok(());
        }
        let rows = root.inside("sheetData", "row");
        let last = rows.iter().map(|row| row.value("r").parse::<u32>().unwrap()).max();
        prop_assert_eq!(edit.last_row(), last.unwrap_or(0), "{}", xml);
        let merges = root.inside("mergeCells", "mergeCell");
        let merges: Vec<CellRange> = merges.iter().map(|merge| r(merge.value("ref"))).collect();
        prop_assert_eq!(edit.merged_ranges(), merges, "{}", xml);
        let filter = root.children.iter().find(|child| child.name() == "autoFilter");
        let filter = filter.map(|filter| r(filter.value("ref")));
        prop_assert_eq!(edit.filter_range(), filter, "{}", xml);
        let count = root.inside("tableParts", "tablePart").len() + 1;
        let written = got.unwrap();
        prop_assert!(written.contains(&format!(r#"<tableParts count="{count}">"#)), "{}", written);
        prop_assert_eq!(written.matches("<tableParts").count(), 1, "{}", written);
    }
}
