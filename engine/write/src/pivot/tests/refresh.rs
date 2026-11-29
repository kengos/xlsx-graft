//! What `PivotRefresh::apply` writes to a pivot cache definition it marks
//! (`refreshOnLoad="1"` on the root and no other change), the one it leaves
//! as it is (already true, or not a cache definition it can read), and a
//! part it cannot read.

use super::{
    ALPHA, CACHE1, DATA, NS, PivotRefresh, R, STRICT_NS, Spec, cache, cache_with, marked_cache,
    marked_in, open, part, refresh, zip,
};
use crate::{PackageEdit, WriteError, WriteLimits};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::PartName;

const SOURCE: &str = r#"<worksheetSource ref="A1:C5" sheet="Data"/>"#;

/// The text of the first cache of the package after `apply` for `DATA`.
fn written(text: &str) -> (Vec<String>, String, bool) {
    let caches = [text.to_owned()];
    let run = refresh(zip(&Spec::two(&caches)), &[DATA]);
    let part = run.part(CACHE1).unwrap();
    (run.marked.clone(), part, run.holds(text))
}

#[test]
fn the_root_gets_refresh_on_load_after_its_attributes_and_nothing_else_changes() {
    let (marked, part, copied) = written(&cache(SOURCE));
    assert_eq!(marked, [CACHE1]);
    assert_eq!(part, marked_cache(SOURCE));
    assert!(!copied);
}

#[test]
fn a_part_with_a_declaration_comments_and_other_children_keeps_every_other_byte() {
    let before = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<!-- a --><pivotCacheDefinition xmlns=\"{NS}\" xmlns:r=\"{R}\" refreshOnLoad=\"0\" refreshOnLoad2=\"x\"><cacheSource type=\"worksheet\"><worksheetSource ref=\"A1:C5\" sheet=\"Data\"/></cacheSource><cacheFields count=\"1\"><cacheField name=\"a\" refreshOnLoad=\"0\"><sharedItems/></cacheField></cacheFields><!-- b --><extLst/></pivotCacheDefinition>\r\n"
    );
    let after = before.replacen(r#"refreshOnLoad="0""#, r#"refreshOnLoad="1""#, 1);
    let (marked, part, _) = written(&before);
    assert_eq!(marked, [CACHE1]);
    assert_eq!(part, after);
}

#[test]
fn a_root_that_is_already_true_is_not_written_again() {
    for value in ["1", "true", " 1 ", "true ", " true"] {
        let text = cache_with(&format!(r#"refreshOnLoad="{value}" invalid="1""#), SOURCE);
        let (marked, part, copied) = written(&text);
        assert_eq!(marked, Vec::<String>::new(), "{value}");
        assert_eq!(part, text, "{value}");
        assert!(copied, "{value}");
    }
}

#[test]
fn a_root_whose_refresh_on_load_is_not_true_gets_it_in_place() {
    for value in ["0", "false", "yes", ""] {
        let text = cache_with(&format!(r#"refreshOnLoad="{value}" invalid="1""#), SOURCE);
        let expected = cache_with(r#"refreshOnLoad="1" invalid="1""#, SOURCE);
        let (marked, part, _) = written(&text);
        assert_eq!(marked, [CACHE1], "{value:?}");
        assert_eq!(part, expected, "{value:?}");
    }
}

#[test]
fn a_root_with_a_prefix_or_in_the_strict_namespace_is_marked() {
    let prefixed = format!(
        r#"<p:pivotCacheDefinition xmlns:p="{NS}"><p:cacheSource><p:worksheetSource sheet="Data"/></p:cacheSource></p:pivotCacheDefinition>"#
    );
    let strict = format!(
        r#"<pivotCacheDefinition xmlns="{STRICT_NS}"><cacheSource><worksheetSource sheet="Data"/></cacheSource></pivotCacheDefinition>"#
    );
    for text in [prefixed, strict] {
        let (marked, part, _) = written(&text);
        assert_eq!(marked, [CACHE1], "{text}");
        assert_eq!(
            part,
            text.replacen('>', r#" refreshOnLoad="1">"#, 1),
            "{text}"
        );
    }
}

#[test]
fn a_part_that_is_not_a_pivot_cache_definition_of_the_main_namespace_is_not_marked() {
    let other_namespace = r#"<pivotCacheDefinition xmlns="urn:other"><cacheSource><worksheetSource sheet="Data"/></cacheSource></pivotCacheDefinition>"#.to_owned();
    let other_root = format!(
        r#"<pivotTableDefinition xmlns="{NS}"><cacheSource><worksheetSource sheet="Data"/></cacheSource></pivotTableDefinition>"#
    );
    let unbound = r#"<pivotCacheDefinition><cacheSource><worksheetSource sheet="Data"/></cacheSource></pivotCacheDefinition>"#.to_owned();
    for text in [other_namespace, other_root, unbound] {
        let (marked, part, copied) = written(&text);
        assert_eq!(marked, Vec::<String>::new(), "{text}");
        assert_eq!(part, text);
        assert!(copied);
    }
}

#[test]
fn a_part_whose_xml_is_not_well_formed_is_not_marked_even_when_the_fault_is_after_the_source() {
    let tail = format!(
        r#"<pivotCacheDefinition xmlns="{NS}"><cacheSource><worksheetSource sheet="Data"/></cacheSource><cacheFields>"#
    );
    for text in [tail, "not xml".to_owned(), "<!-- no root -->".to_owned()] {
        let (marked, part, copied) = written(&text);
        assert_eq!(marked, Vec::<String>::new(), "{text}");
        assert_eq!(part, text);
        assert!(copied);
    }
}

/// The index in `bytes` of the first place `bytes` holds `needle`.
fn position(bytes: &[u8], needle: &[u8]) -> usize {
    (bytes.windows(needle.len()))
        .position(|window| window == needle)
        .unwrap()
}

/// The names of the caches `apply` marks for `DATA` in the package of
/// `bytes`, without writing the package.
fn applied(bytes: Vec<u8>) -> Result<Vec<PartName>, WriteError> {
    let mut package = open(bytes);
    let pivot = PivotRefresh::open(
        &mut package,
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    let mut edit = PackageEdit::new(package);
    pivot.unwrap().unwrap().apply(&mut edit, &[part(DATA)])
}

#[test]
fn a_part_whose_zip_entry_is_damaged_is_not_marked() {
    let text = cache(SOURCE);
    let caches = [text.clone()];
    let mut bytes = zip(&Spec::two(&caches));
    // The stored bytes no longer match the CRC-32 the entry gives.
    let at = position(&bytes, br#"invalid="1""#);
    bytes[at + 9] = b'2';
    assert_eq!(applied(bytes).unwrap(), []);
}

#[test]
fn a_part_whose_zip_entry_cannot_be_opened_is_not_marked() {
    let caches = [cache(SOURCE)];
    let mut bytes = zip(&Spec::two(&caches));
    let name = b"xl/pivotCache/pivotCacheDefinition1.xml";
    let local = (0..bytes.len()).find(|&at| {
        let rest = bytes.get(at..).unwrap_or_default();
        rest.starts_with(b"PK\x03\x04")
            && rest
                .get(30..)
                .is_some_and(|name_at| name_at.starts_with(name))
    });
    let central = (0..bytes.len()).find(|&at| {
        let rest = bytes.get(at..).unwrap_or_default();
        rest.starts_with(b"PK\x01\x02")
            && rest
                .get(46..)
                .is_some_and(|name_at| name_at.starts_with(name))
    });
    // Compression method 14 (LZMA), which the zip reader does not read.
    bytes[local.unwrap() + 8] = 14;
    bytes[central.unwrap() + 10] = 14;
    assert_eq!(applied(bytes).unwrap(), []);
}

#[test]
fn a_package_whose_workbook_cannot_be_read_gives_none() {
    let mut bytes = zip(&Spec::two(&[]));
    // The root is no longer closed, and the CRC-32 no longer matches.
    let at = position(&bytes, b"</workbook>");
    bytes[at + 2] = b'W';
    let mut package = open(bytes);
    let mut diagnostics = Diagnostics::new();
    let pivot = PivotRefresh::open(&mut package, &WriteLimits::default(), &mut diagnostics);
    assert!(pivot.unwrap().is_none());
    assert!(!diagnostics.records().is_empty());
}

#[test]
fn a_cache_is_marked_in_a_workbook_that_links_it_from_a_sheet() {
    let caches = [cache(SOURCE)];
    let spec = Spec {
        cache_owner: 1,
        ..Spec::two(&caches)
    };
    assert_eq!(marked_in(&spec, &[DATA]), [CACHE1]);
    assert_eq!(marked_in(&spec, &[ALPHA]), Vec::<String>::new());
}
