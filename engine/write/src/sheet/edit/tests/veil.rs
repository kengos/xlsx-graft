//! Which worksheets the calls that depend on a kind of child refuse for a
//! markup compatibility element around an element of that kind, or inside one
//! whose content is read: each kind in each form of the table of
//! `WrappedChildren`, with the whole refusal, and the calls that do not ask.

use super::wrapped::MC;
use super::{NS, R, SHEET, outcome, r};
use crate::sheet::{AutoFilter, SheetEdit, SheetProtection, Veiled, WorksheetChild};

/// A kind, its start tag, and its child and grandchild, which are open.
struct Kind {
    kind: WorksheetChild,
    start: &'static str,
    child: &'static str,
    deeper: &'static str,
}

const KINDS: [Kind; 5] = [
    Kind {
        kind: WorksheetChild::TableParts,
        start: r#"tableParts count="1""#,
        child: r#"tablePart r:id="rId1""#,
        deeper: "extLst",
    },
    Kind {
        kind: WorksheetChild::AutoFilter,
        start: r#"autoFilter ref="A1:B2""#,
        child: r#"filterColumn colId="0""#,
        deeper: "filters",
    },
    Kind {
        kind: WorksheetChild::SortState,
        start: r#"sortState ref="A1:B2""#,
        child: r#"sortCondition ref="A1:A2""#,
        deeper: "extLst",
    },
    Kind {
        kind: WorksheetChild::MergeCells,
        start: r#"mergeCells count="1""#,
        child: r#"mergeCell ref="A1:B2""#,
        deeper: "extLst",
    },
    Kind {
        kind: WorksheetChild::SheetData,
        start: "sheetData",
        child: r#"row r="3""#,
        deeper: r#"c r="A3""#,
    },
];

/// The element of the start tag `start` around `content`.
fn element(start: &str, content: &str) -> String {
    let name = start.split(' ').next().unwrap();
    format!("<{start}>{content}</{name}>")
}

fn alternate(content: &str) -> String {
    element("mc:AlternateContent", content)
}

fn choice(content: &str) -> String {
    element(r#"mc:Choice Requires="x""#, content)
}

fn fallback(content: &str) -> String {
    element("mc:Fallback", content)
}

impl Kind {
    /// The element with a wrapper, or none, as `inside` its child.
    fn holding(&self, inside: &str) -> String {
        element(self.start, &element(self.child, inside))
    }

    /// Whether what the element holds is read too, and not its start tag alone.
    fn is_read_inside(&self) -> bool {
        match self.kind {
            WorksheetChild::AutoFilter | WorksheetChild::SortState => false,
            WorksheetChild::TableParts | WorksheetChild::MergeCells | WorksheetChild::SheetData => {
                true
            }
            other => panic!("no case for {other:?}"),
        }
    }

    /// The children of the root in which the kind is veiled.
    fn veiled(&self) -> Vec<String> {
        let mut bodies = self.around();
        if self.is_read_inside() {
            bodies.extend(self.inside());
        }
        bodies
    }

    /// Markup compatibility elements around the element.
    fn around(&self) -> Vec<String> {
        let whole = self.holding("");
        let other = "<sheetCalcPr/>";
        vec![
            // In an `mc:Choice` or an `mc:Fallback`, in any place.
            alternate(&choice(&whole)),
            alternate(&choice(&format!("{other}{whole}"))),
            alternate(&format!("{}{}", choice(other), choice(&whole))),
            alternate(&format!("{}{}", choice(""), fallback(&whole))),
            alternate(&choice(&format!("<{}/>", self.start))),
            // In nested wrappers.
            alternate(&choice(&alternate(&choice(&whole)))),
            alternate(&fallback(&format!("{}{whole}", alternate(&choice(other))))),
            // In markup that is not well made.
            alternate(&whole),
            choice(&whole),
            choice(&choice(&whole)),
            fallback(&format!("{other}{whole}")),
        ]
    }

    /// Markup compatibility elements inside the element.
    fn inside(&self) -> Vec<String> {
        let child = element(self.child, "");
        let deeper = element(self.deeper, "");
        vec![
            // As a child of the element.
            element(self.start, &alternate(&choice(&child))),
            element(self.start, &format!("{child}{}", alternate(""))),
            element(self.start, &fallback(&child)),
            // Deeper in the element.
            self.holding(&alternate(&choice(&deeper))),
            self.holding(&element(self.deeper, &alternate(&fallback("<f/>")))),
        ]
    }

    /// The children of the root in which the kind is not veiled.
    fn plain(&self) -> Vec<String> {
        let whole = self.holding("");
        let view = |content: &str| {
            element(
                "customSheetViews",
                &element("customSheetView guid=\"{0}\"", content),
            )
        };
        // What Excel writes in a wrapper: the form controls and the objects.
        let controls = alternate(&choice(&element(
            "controls",
            &alternate(&choice(r#"<control shapeId="1025"/>"#)),
        )));
        let objects = element("oleObjects", &alternate(&choice("<oleObject/>")));
        let beside = |other: &str| match self.kind {
            WorksheetChild::TableParts => format!("{other}{whole}"),
            _ => format!("{whole}{other}"),
        };
        let mut bodies = vec![
            whole.clone(),
            // In an element of another kind in a wrapper.
            alternate(&choice(&view(&whole))),
            alternate(&choice(&view(&alternate(&choice(&whole))))),
            view(&alternate(&choice(&whole))),
            // A wrapper with no end tag.
            self.holding("<mc:AlternateContent/>"),
            element(self.start, "<mc:AlternateContent/>"),
            format!("<mc:AlternateContent/>{whole}"),
            // A wrapper around or inside another kind.
            beside(&controls),
            beside(&objects),
            beside(&element("q:x xmlns:q=\"urn:q\"", &alternate(""))),
            // An element of another namespace with the name of the kind.
            alternate(&choice(&format!(
                r#"<q:{} xmlns:q="urn:q"/>"#,
                self.kind.local_name()
            ))),
        ];
        if !self.is_read_inside() {
            bodies.extend(self.inside());
        }
        bodies
    }

    /// The worksheet with the child `child`, and a `sheetData` when that is
    /// not the kind.
    fn sheet(&self, child: &str) -> String {
        match self.kind {
            WorksheetChild::SheetData => worksheet(child),
            _ => worksheet(&format!("<sheetData/>{child}")),
        }
    }
}

fn worksheet(body: &str) -> String {
    format!(r#"<worksheet xmlns="{NS}" xmlns:r="{R}" {MC}>{body}</worksheet>"#)
}

fn add(edit: &mut SheetEdit) {
    edit.add_table_part("rId7".to_owned());
}

fn set(edit: &mut SheetEdit) {
    edit.set_auto_filter(AutoFilter::new(r("D1:E5")));
}

/// The refusal of the element `kind` for the first markup compatibility
/// element of `xml`.
fn refused(xml: &str, kind: WorksheetChild) -> String {
    let (offset, name) = (xml.find("<mc:").unwrap(), kind.local_name());
    format!(
        "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
    )
}

/// A call and the kinds it is refused for.
type Call = (fn(&mut SheetEdit), &'static [WorksheetChild]);

const CALLS: [Call; 3] = [
    (
        add,
        &[
            WorksheetChild::TableParts,
            WorksheetChild::AutoFilter,
            WorksheetChild::MergeCells,
            WorksheetChild::SheetData,
        ],
    ),
    (
        set,
        &[WorksheetChild::AutoFilter, WorksheetChild::SortState],
    ),
    // The sort of a sheet with no filter is not the filter's.
    (SheetEdit::remove_auto_filter, &[WorksheetChild::AutoFilter]),
];

#[test]
fn a_veiled_kind_refuses_each_call_that_depends_on_it() {
    for case in KINDS {
        for body in case.veiled() {
            let xml = case.sheet(&body);
            for (number, (call, kinds)) in CALLS.into_iter().enumerate() {
                let got = outcome(&xml, call);
                if kinds.contains(&case.kind) {
                    assert_eq!(got, Err(refused(&xml, case.kind)), "{number} {body}");
                } else {
                    assert!(got.is_ok(), "{number} {body} {got:?}");
                }
            }
        }
    }
}

#[test]
fn a_kind_that_is_not_veiled_refuses_no_call() {
    for case in KINDS {
        for body in case.plain() {
            let xml = case.sheet(&body);
            for (number, (call, _)) in CALLS.into_iter().enumerate() {
                let got = outcome(&xml, call);
                assert!(got.is_ok(), "{number} {body} {got:?}");
            }
        }
    }
}

#[test]
fn what_a_table_grows_beside_is_known_unless_one_of_three_kinds_is_veiled() {
    let known = |case: &Kind, body: &str| super::open(&case.sheet(body)).table_neighbors_known();
    let depends = [
        WorksheetChild::AutoFilter,
        WorksheetChild::MergeCells,
        WorksheetChild::SheetData,
    ];
    for case in KINDS {
        for body in case.veiled() {
            let expected = !depends.contains(&case.kind);
            assert_eq!(known(&case, &body), expected, "{body}");
        }
        for body in case.plain() {
            assert!(known(&case, &body), "{body}");
        }
    }
}

#[test]
fn a_veiled_sort_refuses_the_removal_of_a_filter() {
    let sort = &KINDS[2];
    for body in sort.veiled() {
        let xml = sort.sheet(&format!(r#"<autoFilter ref="A1:B2"/>{body}"#));
        assert_eq!(
            outcome(&xml, SheetEdit::remove_auto_filter),
            Err(refused(&xml, WorksheetChild::SortState)),
            "{body}"
        );
    }
}

#[test]
fn the_first_veiled_kind_of_the_part_is_the_one_named() {
    let merges = alternate(&choice("<mergeCells/>"));
    let sort = alternate(&choice("<sortState/><mergeCells/><sortState/>"));
    let xml = worksheet(&format!("<sheetData/>{merges}{sort}"));
    let at = |text: &str| u64::try_from(xml.find(text).unwrap()).unwrap();
    let (merges, sort) = (
        Veiled {
            kind: WorksheetChild::MergeCells,
            offset: at(&merges),
        },
        Veiled {
            kind: WorksheetChild::SortState,
            offset: at(&sort),
        },
    );
    let edit = super::open(&xml);
    for (kinds, expected) in [
        (vec![sort.kind, merges.kind], Some(merges)),
        (vec![sort.kind], Some(sort)),
        (vec![WorksheetChild::SheetData], None),
        (vec![], None),
    ] {
        assert_eq!(edit.veiled(&kinds), expected);
    }
    // Two calls: each of the kinds they depend on counts.
    let both = |edit: &mut SheetEdit| {
        set(edit);
        add(edit);
    };
    assert_eq!(outcome(&xml, both), Err(refused(&xml, merges.kind)));
    assert_eq!(
        outcome(&xml, set).unwrap_err(),
        refused(&xml, sort.kind).replace(&merges.offset.to_string(), &sort.offset.to_string())
    );
}

#[test]
fn a_merge_and_a_protection_do_not_ask() {
    // Known: `merge` writes beside what the wrapper holds.
    let merge = |edit: &mut SheetEdit| edit.merge(r("D1:E2")).unwrap();
    let held = alternate(&choice(r#"<mergeCell ref="A1:B2"/>"#));
    let xml = |count: u32, added: &str| {
        worksheet(&format!(
            r#"<sheetData/><mergeCells count="{count}">{held}{added}</mergeCells>"#
        ))
    };
    assert_eq!(
        outcome(&xml(1, ""), merge),
        Ok(xml(1, r#"<mergeCell ref="D1:E2"/>"#))
    );
    let protect = |edit: &mut SheetEdit| edit.protect(SheetProtection::default());
    let held = alternate(&fallback(r#"<sheetProtection sheet="1"/>"#));
    let got = outcome(&worksheet(&format!("<sheetData/>{held}")), protect).unwrap();
    assert!(got.contains(&held), "{got}");
    assert_eq!(got.matches("<sheetProtection").count(), 2, "{got}");
}
