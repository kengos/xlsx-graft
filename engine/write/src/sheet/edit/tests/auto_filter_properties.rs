//! A worksheet made at random, whose root holds `autoFilter`s and other
//! children in any order, some of them broken, given a new auto filter or
//! none: it is refused with a diagnostic, or what is written is the part
//! without its `autoFilter` and `sortState`, with the new `autoFilter` once,
//! and is read again.

use super::{NS, Sink, open, package, part, r, zip};
use crate::sheet::SheetEdit;
use crate::{PackageEdit, WriteLimits};
use proptest::prelude::*;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;

/// The children of the root that `set_auto_filter` leaves out. `P` is where
/// the prefix of the root goes.
const FILTERS: &[&str] = &[
    r#"<PautoFilter ref="A1:B9"/>"#,
    "<PautoFilter/>",
    r#"<PautoFilter ref="not a range" ref2="&lt;"><PfilterColumn colId="0"/><!-- c --></PautoFilter>"#,
    r#"<PautoFilter ref="A1:B9"><PsortState ref="A2:B9"/><PextLst><Pext uri="u"/></PextLst></PautoFilter>"#,
    r#"<PautoFilter ref="A1:B9"><PautoFilter ref="A1:B2"/></PautoFilter>"#,
    r#"<PsortState ref="A2:B9"><PsortCondition ref="B2:B9"/></PsortState>"#,
];

/// The children it writes as they were.
const OTHERS: &[&str] = &[
    r#"<PsheetPr filterMode="1"/>"#,
    r#"<PsheetData><Prow r="1"/></PsheetData>"#,
    r#"<PsheetProtection sheet="1"/>"#,
    r#"<PmergeCells count="1"><PmergeCell ref="A1:B1"/></PmergeCells>"#,
    r#"<PcustomSheetViews><PcustomSheetView guid="g"><PautoFilter ref="A1:B2"/></PcustomSheetView></PcustomSheetViews>"#,
    "<PpageMargins/>",
    r#"<o:autoFilter xmlns:o="urn:o" ref="A1:B2"/>"#,
    "<!-- <autoFilter/> -->",
    "<?autoFilter ref?>",
    "\n  ",
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><Pcontrols/></mc:Choice></mc:AlternateContent>"#,
    ),
];

/// Children that are refused (the wrapper of a `sortState` only when the filter
/// changes), or that break the XML. Each is a tag or a whole element, or has a
/// quote that is never closed: a child that stopped inside a tag would take the
/// text of the child after it into that tag.
const BROKEN: &[&str] = &[
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><PautoFilter ref="A1:B2"/></mc:Choice></mc:AlternateContent>"#,
    ),
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"/><mc:Fallback><PautoFilter ref="A1:B2"/></mc:Fallback></mc:AlternateContent>"#,
    ),
    concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"/><mc:Fallback><PsortState ref="A2:B2"/></mc:Fallback></mc:AlternateContent>"#,
    ),
    r#"<PautoFilter ref="A1:B2">"#,
    "</PsortState>",
    r#"<PautoFilter ref="A1:B2" ref="A1:B3"/>"#,
    "<PautoFilter ref=A1:B2/>",
    "<PautoFilter ref=\"A1:B2/>",
    "<q:autoFilter/>",
    "<PautoFilter<>",
    "&undefined;",
];

/// A child of the root, and whether `set_auto_filter` leaves it out.
type Child = (&'static str, bool);

/// The children of the root: at most one of them is of `BROKEN`, because the
/// open quotes of two would close each other.
fn children() -> impl Strategy<Value = Vec<Child>> {
    let child = prop_oneof![
        1 => proptest::sample::select(FILTERS).prop_map(|text| (text, true)),
        2 => proptest::sample::select(OTHERS).prop_map(|text| (text, false)),
    ];
    let broken = (
        proptest::sample::select(BROKEN),
        any::<prop::sample::Index>(),
    );
    (
        proptest::collection::vec(child, 0..8),
        proptest::option::weighted(0.3, broken),
    )
        .prop_map(|(mut children, broken)| {
            if let Some((text, at)) = broken {
                children.insert(at.index(children.len() + 1), (text, false));
            }
            children
        })
}

/// The sheet `xml` with the auto filter `range`, or how many diagnostics it
/// was refused with. An error of the call or of the writer fails the test.
fn filtered(xml: &str, range: Option<&str>) -> Result<String, usize> {
    let mut package = package(zip(&[xml], &[]));
    let (limits, mut diagnostics) = (WriteLimits::default(), Diagnostics::new());
    let name = part(super::SHEET);
    let opened = SheetEdit::open(&mut package, &name, &limits, &mut diagnostics).unwrap();
    let Some(mut sheet) = opened else {
        return Err(diagnostics.records().len());
    };
    sheet.set_auto_filter(range.map(r)).unwrap();
    let mut edit = PackageEdit::new(package);
    sheet.apply(&mut edit).unwrap();
    let written = edit.finish(
        Sink::default(),
        &mut MemorySpools,
        &limits,
        &mut diagnostics,
    );
    match written.unwrap() {
        Some(sink) => Ok(super::Output { bytes: sink.bytes }.sheet()),
        None => Err(diagnostics.records().len()),
    }
}

proptest! {
    #[test]
    fn a_worksheet_is_refused_or_written_with_the_new_filter_alone(
        children in children(),
        prefixed in any::<bool>(),
        range in proptest::option::of(Just("C3:XFD1048576")),
        cut in proptest::option::weighted(0.1, 1..400_usize),
    ) {
        let (prefix, xmlns) = if prefixed { ("x:", "xmlns:x") } else { ("", "xmlns") };
        let whole = |body: String| {
            let body = body.replace("<P", &format!("<{prefix}")).replace("</P", &format!("</{prefix}"));
            format!(r#"<{prefix}worksheet {xmlns}="{NS}">{body}</{prefix}worksheet>"#)
        };
        let all = |kept: &dyn Fn(bool) -> bool| {
            whole(children.iter().filter(|(_, out)| kept(*out)).map(|(text, _)| *text).collect())
        };
        let mut xml = all(&|_| true);
        let cut = cut.filter(|&at| at < xml.len());
        xml.truncate(cut.unwrap_or(xml.len()));
        match filtered(&xml, range) {
            Err(diagnostics) => prop_assert!(diagnostics > 0),
            Ok(got) => {
                // A part whose root is cut off is not written, and neither is
                // one with an `autoFilter` in a wrapper, or with a `sortState`
                // in one when the filter changes.
                prop_assert_eq!(cut, None);
                let wrapped = |element: &str| {
                    (children.iter()).any(|(text, _)| text.starts_with("<mc:") && text.contains(element))
                };
                let has = children.iter().any(|(text, _)| text.starts_with("<PautoFilter"));
                prop_assert!(!wrapped("<PautoFilter"));
                prop_assert!(!(wrapped("<PsortState") && (range.is_some() || has)));
                let element = format!(r#"<{prefix}autoFilter ref="C3:XFD1048576"/>"#);
                let written = usize::from(range.is_some());
                prop_assert_eq!(got.matches(&element).count(), written);
                let left = if written == 1 || has { all(&|out| !out) } else { xml };
                prop_assert_eq!(got.replace(&element, ""), left);
                // It is read again, without a diagnostic.
                drop(open(&got));
            }
        }
    }
}
