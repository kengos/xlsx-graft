//! A property of the filter calls on a worksheet of any shape: the children of
//! the root repeated, out of order, wrapped in `mc:AlternateContent`, with a
//! wrong `count` or an attribute twice, a root with a prefix, and XML that is
//! cut. Nothing panics, and the package written is read again with the filter
//! asked for, or there is no package.

use super::wrapped::MC;
use super::{NS, Output, SHEET, package, part, r, sheet, zip};
use crate::sheet::{AutoFilter, SheetEdit};
use crate::tests::Sink;
use crate::{PackageEdit, WriteLimits};
use proptest::prelude::*;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;

const COMMENT: &str = "<!-- <autoFilter/> -->";

/// The children a worksheet is made of; `{p}` is the prefix of the root.
const CHILDREN: &[&str] = &[
    "<{p}sheetData/>",
    r#"<{p}sheetData><{p}row r="1"/></{p}sheetData>"#,
    "<{p}sheetProtection/>",
    r#"<{p}autoFilter ref="A1:C9"/>"#,
    r#"<{p}autoFilter ref="A1:C9"><{p}filterColumn colId="0"/><{p}sortState ref="A2:C9"/></{p}autoFilter>"#,
    r#"<{p}autoFilter ref="A1:C9" ref="A1:C8"/>"#,
    r#"<{p}autoFilter ref="nothing" xmlns:q="urn:q" q:a="1"></{p}autoFilter>"#,
    r#"<{p}sortState ref="A2:C9"/>"#,
    r#"<{p}mergeCells count="7"><{p}mergeCell ref="E1:F2"/></{p}mergeCells>"#,
    r#"<{p}customSheetViews><{p}customSheetView><{p}autoFilter/></{p}customSheetView></{p}customSheetViews>"#,
    "<{p}pageMargins/>",
    COMMENT,
    r#"<q:autoFilter xmlns:q="urn:q"/>"#,
];

/// `count` children of [`CHILDREN`], one after another.
fn children(count: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(CHILDREN), count)
        .prop_map(|children| children.concat())
}

/// A child, alone or, with others, in a wrapper of one or two `mc:Choice` and
/// an `mc:Fallback`.
fn child() -> impl Strategy<Value = String> {
    let wrapper = (
        children(0..4),
        proptest::option::of(children(0..4)),
        children(0..3),
    )
        .prop_map(|(first, second, fallback)| {
            let choice =
                |content: String| format!(r#"<mc:Choice Requires="x14">{content}</mc:Choice>"#);
            let (first, second) = (choice(first), second.map_or(String::new(), choice));
            format!(
                "<mc:AlternateContent {MC}>{first}{second}<mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"
            )
        });
    prop_oneof![5 => children(1..2), 1 => wrapper]
}

/// A worksheet, whole or cut at a share (of 1,000) of its length.
fn worksheet() -> impl Strategy<Value = String> {
    let cut = prop_oneof![4 => Just(1_000_usize), 1 => 0..1_000_usize];
    (proptest::collection::vec(child(), 0..7), any::<bool>(), cut).prop_map(
        |(children, prefixed, cut)| {
            let body = children.concat();
            let xml = if prefixed {
                format!(
                    r#"<x:worksheet xmlns:x="{NS}">{}</x:worksheet>"#,
                    body.replace("{p}", "x:")
                )
            } else {
                sheet(&body.replace("{p}", ""))
            };
            xml[..xml.len() * cut / 1_000].to_owned()
        },
    )
}

/// The part written after `filter` is set (`true`) or removed, `None` when the
/// part cannot be opened or is refused, which a diagnostic says.
fn written(xml: &str, filter: bool) -> Option<String> {
    let limits = WriteLimits::default();
    let mut package = package(zip(&[xml], &[]));
    let mut diagnostics = Diagnostics::new();
    let opened = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics).unwrap();
    let output = opened.and_then(|mut edit| {
        if filter {
            edit.set_auto_filter(AutoFilter::new(r("B2:D10")));
        } else {
            edit.remove_auto_filter();
        }
        let mut out = PackageEdit::new(package);
        edit.apply(&mut out).unwrap();
        out.finish(
            Sink::default(),
            &mut MemorySpools,
            &limits,
            &mut diagnostics,
        )
        .unwrap()
    });
    assert_eq!(output.is_none(), !diagnostics.records().is_empty(), "{xml}");
    output.map(|sink| Output { bytes: sink.bytes }.sheet())
}

proptest! {
    #[test]
    fn a_worksheet_of_any_shape_is_written_with_the_filter_or_refused(
        xml in worksheet(),
        filter in any::<bool>(),
    ) {
        let Some(first) = written(&xml, filter) else {
            return Ok(());
        };
        let new = usize::from(filter);
        prop_assert_eq!(first.matches(r#"autoFilter ref="B2:D10"/>"#).count(), new, "{}", first);
        prop_assert_eq!(first.matches(r#"autoFilter ref="A1:C9""#).count(), 0, "{}", first);
        // The filters of the sheet in `CHILDREN` are the ones with a `ref`: with
        // none to remove nothing changes, else the sort is gone with the filter.
        if filter || xml.contains("autoFilter ref=") {
            prop_assert_eq!(first.matches(r#"sortState ref="A2:C9"/>"#).count(), 0, "{}", first);
        } else {
            prop_assert_eq!(&first, &xml);
        }
        // What is written is opened again, and the same call changes nothing but
        // the place of a comment, which the filter written goes after.
        let plain = |text: &str| text.replace(COMMENT, "");
        let second = written(&first, filter);
        prop_assert_eq!(second.as_deref().map(plain), Some(plain(&first)), "{}", xml);
    }
}
