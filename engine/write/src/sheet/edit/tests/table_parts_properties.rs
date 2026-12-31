//! A property of `add_table_part` on a worksheet of any shape: `tableParts`
//! repeated, out of order, wrapped in `mc:AlternateContent` as a filter and
//! merged ranges are, with a wrong
//! `count` or an attribute twice, a root with a prefix, and XML that is cut.
//! Nothing panics, and the package written is read again with the table
//! part, or there is no package.

use super::wrapped::MC;
use super::{NS, Output, R, SHEET, package, part, zip};
use crate::sheet::SheetEdit;
use crate::tests::Sink;
use crate::{PackageEdit, WriteLimits};
use proptest::prelude::*;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;

/// The children a worksheet is made of; `{p}` is the prefix of the root.
const CHILDREN: &[&str] = &[
    "<{p}sheetData/>",
    r#"<{p}sheetData><{p}row r="1"/></{p}sheetData>"#,
    "<{p}pageMargins/>",
    "<{p}tableParts/>",
    r#"<{p}tableParts count="4294967296"></{p}tableParts>"#,
    r#"<{p}tableParts count="7"><{p}tablePart r:id="rId1"/><!--c--><{p}tablePart r:id="rId2"></{p}tablePart></{p}tableParts>"#,
    r#"<{p}tableParts count="1" count="2"><{p}tablePart r:id="rId1" r:id="rId1"/></{p}tableParts>"#,
    r#"<{p}tableParts xmlns:r="urn:r" count="x"><q:tablePart xmlns:q="urn:q"/></{p}tableParts>"#,
    r#"<q:tableParts xmlns:q="urn:q"/>"#,
    "<{p}extLst><{p}tableParts/></{p}extLst>",
    r#"<{p}autoFilter ref="A1:B2"/>"#,
    r#"<{p}mergeCells count="1"><{p}mergeCell ref="A1:B2"/></{p}mergeCells>"#,
    "<!-- <tableParts/> -->",
];

/// `count` children of [`CHILDREN`], one after another.
fn children(count: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(CHILDREN), count)
        .prop_map(|children| children.concat())
}

/// A child, alone or, with others, in a wrapper.
fn child() -> impl Strategy<Value = String> {
    let wrapper = (children(0..3), children(0..3)).prop_map(|(choice, fallback)| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
        )
    });
    prop_oneof![5 => children(1..2), 1 => wrapper]
}

/// A worksheet, whole or cut at a share (of 1,000) of its length.
fn worksheet() -> impl Strategy<Value = String> {
    let cut = prop_oneof![4 => Just(1_000_usize), 1 => 0..1_000_usize];
    let body = proptest::collection::vec(child(), 0..5);
    (body, any::<bool>(), cut).prop_map(|(children, prefixed, cut)| {
        let (p, xmlns) = if prefixed { ("x:", ":x") } else { ("", "") };
        let body = children.concat().replace("{p}", p);
        let xml =
            format!(r#"<{p}worksheet xmlns{xmlns}="{NS}" xmlns:r="{R}">{body}</{p}worksheet>"#);
        xml[..xml.len() * cut / 1_000].to_owned()
    })
}

/// The part written with the `tablePart` of `id` added, `None` when the part
/// cannot be opened or is refused, which a diagnostic says.
fn written(xml: &str, id: &str) -> Option<String> {
    let limits = WriteLimits::default();
    let mut package = package(zip(&[xml], &[]));
    let mut diagnostics = Diagnostics::new();
    let opened = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics).unwrap();
    let output = opened.and_then(|mut edit| {
        edit.add_table_part(id.to_owned());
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
    fn a_worksheet_of_any_shape_is_written_with_the_table_part_or_refused(xml in worksheet()) {
        let Some(first) = written(&xml, "rId8") else {
            return Ok(());
        };
        prop_assert_eq!(first.matches(r#":id="rId8"/>"#).count(), 1, "{}", first);
        // What is written has one `tableParts`, which a second edit finds and
        // adds to: the `count` it writes is one more.
        let second = written(&first, "rId9");
        let expected = {
            let (head, tail) = first.split_once(r#":id="rId8"/>"#).unwrap();
            let start = head.rfind(" count=\"").unwrap() + " count=\"".len();
            let end = start + head[start..].find('"').unwrap();
            let count: usize = head[start..end].parse().unwrap();
            let element = &head[head.rfind('<').unwrap()..];
            format!(
                r#"{}{}{}:id="rId8"/>{element}:id="rId9"/>{tail}"#,
                &head[..start],
                count + 1,
                &head[end..],
            )
        };
        prop_assert_eq!(second.as_deref(), Some(expected.as_str()), "{}", xml);
    }
}
