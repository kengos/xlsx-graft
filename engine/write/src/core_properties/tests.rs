//! `set_core_dates` and `CoreDates`, on small packages built in memory: a
//! package without a core properties part gets one, and a package with one
//! has its `dcterms:modified` written anew and nothing else changed.

use super::{CoreDates, CoreDatesError, set_core_dates, text};
use crate::tests::{open, read, written};
use crate::{PackageEdit, PartWriter, WriteError, WriteLimits};
use std::io::Cursor;
use xlsx_graft_cell::DateTime;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_spool::MemorySpools;

const CP: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const DCTERMS: &str = "http://purl.org/dc/terms/";
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const KIND: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
const OLD_KIND: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties";
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn time(iso: &str) -> DateTime {
    DateTime::from_iso(iso).unwrap()
}

/// Dates created 2026-01-01T00:00:00 and modified 2026-11-28T12:34:56.
fn dates() -> CoreDates {
    CoreDates::new(time("2026-01-01T00:00:00"), time("2026-11-28T12:34:56")).unwrap()
}

/// The zip of a workbook whose package relationships are `rels` besides the
/// one to the workbook, and whose other parts are `parts`, each a name and
/// its content.
fn book(rels: &str, parts: &[(&str, &str)]) -> Vec<u8> {
    let types = concat!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
    );
    let core_override = r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#;
    let has_core = parts.iter().any(|(name, _)| *name == "docProps/core.xml");
    let types = format!(
        "{types}{}</Types>",
        if has_core { core_override } else { "" }
    );
    let main = format!(
        r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>{rels}</Relationships>"#
    );
    let mut entries = vec![
        ("[Content_Types].xml", types),
        ("_rels/.rels", main),
        ("xl/workbook.xml", "<workbook/>".to_owned()),
    ];
    entries.extend(parts.iter().map(|(name, xml)| (*name, (*xml).to_owned())));
    let pairs: Vec<(&[u8], &[u8])> = (entries.iter())
        .map(|(name, xml)| (name.as_bytes(), xml.as_bytes()))
        .collect();
    written(&pairs)
}

/// The zip `bytes` edited by `set_core_dates` of `dates`, written.
fn edited(bytes: Vec<u8>, dates: &CoreDates) -> Vec<u8> {
    let mut diagnostics = Diagnostics::new();
    let mut edit = PackageEdit::new(open_package(bytes));
    let limits = WriteLimits::default();
    set_core_dates(&mut edit, dates, &limits).unwrap();
    let out = edit
        .finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics)
        .unwrap();
    assert!(
        diagnostics.records().is_empty(),
        "{:?}",
        diagnostics.records()
    );
    out.unwrap()
}

/// The package in `bytes`, whatever the diagnostics it gives.
fn open_package(bytes: Vec<u8>) -> Package<Cursor<Vec<u8>>> {
    let package = Package::open(
        Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    package.unwrap().unwrap()
}

/// The content of the entry `name` of the zip `bytes`, `None` without one.
fn entry(bytes: &[u8], name: &str) -> Option<String> {
    let mut archive = open(bytes.to_vec());
    let index = archive.position(name.as_bytes())?;
    Some(String::from_utf8(read(&mut archive, index)).unwrap())
}

/// The part [`set_core_dates`] adds for the dates `dates()`.
fn added() -> String {
    format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="{CP}" xmlns:dc="{DC}" xmlns:dcterms="{DCTERMS}" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="{XSI}">{}</cp:coreProperties>"#,
        dates_elements("2026-01-01T00:00:00Z", "2026-11-28T12:34:56Z")
    )
}

/// A core properties part whose root declares the namespaces and holds
/// `children`.
fn core(children: &str) -> String {
    format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="{CP}" xmlns:dc="{DC}" xmlns:dcterms="{DCTERMS}" xmlns:xsi="{XSI}">{children}</cp:coreProperties>"#
    )
}

/// The relationship of the package to `docProps/core.xml` of `kind`.
fn rel(kind: &str) -> String {
    format!(r#"<Relationship Id="rId2" Type="{kind}" Target="docProps/core.xml"/>"#)
}

/// The `dcterms:modified` element `set_core_dates` writes for the date text
/// `date`: it declares its own namespaces.
fn new_modified(date: &str) -> String {
    format!(
        r#"<dcterms:modified xmlns:dcterms="{DCTERMS}" xmlns:xsi="{XSI}" xsi:type="dcterms:W3CDTF">{date}</dcterms:modified>"#
    )
}

/// The `dcterms:modified` element of `dates_elements` for `date`.
fn old_modified(date: &str) -> String {
    format!(r#"<dcterms:modified xsi:type="dcterms:W3CDTF">{date}</dcterms:modified>"#)
}

/// The `created` and `modified` elements for `created` and `modified`.
fn dates_elements(created: &str, modified: &str) -> String {
    format!(
        r#"<dcterms:created xsi:type="dcterms:W3CDTF">{created}</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">{modified}</dcterms:modified>"#
    )
}

#[test]
fn dates_without_a_millisecond_are_accepted_and_given_back() {
    let dates =
        CoreDates::new(time("2026-01-01T00:00:00"), time("2026-11-28T12:34:56.000")).unwrap();
    assert_eq!(dates.created(), time("2026-01-01T00:00:00"));
    assert_eq!(dates.modified(), time("2026-11-28T12:34:56"));
}

#[test]
fn a_millisecond_is_refused_in_the_date_that_has_it_and_the_created_is_checked_first() {
    let whole = time("2026-01-01T00:00:00");
    let part = time("2026-01-01T00:00:00.001");
    let error = CoreDates::new(part, whole).unwrap_err();
    assert!(matches!(
        error,
        CoreDatesError::Fraction { field: "created" }
    ));
    let error = CoreDates::new(whole, part).unwrap_err();
    assert!(matches!(
        error,
        CoreDatesError::Fraction { field: "modified" }
    ));
    let error = CoreDates::new(part, part).unwrap_err();
    assert!(matches!(
        error,
        CoreDatesError::Fraction { field: "created" }
    ));
    assert_eq!(
        error.to_string(),
        "the created date has a millisecond, but a core property is written to the second"
    );
}

#[test]
fn the_text_of_a_date_is_w3cdtf_in_utc_with_every_field_padded() {
    assert_eq!(text(time("0001-01-01T00:00:00")), "0001-01-01T00:00:00Z");
    assert_eq!(text(time("9999-12-31T23:59:59")), "9999-12-31T23:59:59Z");
    assert_eq!(text(time("2026-02-03T04:05:06")), "2026-02-03T04:05:06Z");
}

#[test]
fn a_package_without_core_properties_gets_the_part_the_relationship_and_the_override() {
    let bytes = edited(book("", &[]), &dates());
    assert_eq!(entry(&bytes, "docProps/core.xml").unwrap(), added());
    let rels = entry(&bytes, "_rels/.rels").unwrap();
    assert!(
        rels.contains(&format!(
            r#"<Relationship Id="rId2" Type="{KIND}" Target="docProps/core.xml"/>"#
        )),
        "{rels}"
    );
    let types = entry(&bytes, "[Content_Types].xml").unwrap();
    assert_eq!(types.matches("/docProps/core.xml").count(), 1, "{types}");
    // Read back: the package relates to the part, which holds the dates.
    let package = open_package(bytes);
    assert!(
        package
            .relationships()
            .iter()
            .any(|relationship| relationship.rel_type() == KIND)
    );
}

#[test]
fn a_core_part_has_only_its_modified_written_anew() {
    let before = core(&format!(
        r#"<dc:title>Title</dc:title>{}"#,
        dates_elements("2020-02-02T02:02:02Z", "2020-03-03T03:03:03Z")
    ));
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let after = entry(&bytes, "docProps/core.xml").unwrap();
    // `created` of the part is not written anew.
    let expected = before.replace(
        &old_modified("2020-03-03T03:03:03Z"),
        &new_modified("2026-11-28T12:34:56Z"),
    );
    assert_eq!(after, expected);
    // No part or relationship is added.
    assert_eq!(
        entry(&bytes, "_rels/.rels"),
        entry(&book(&rel(KIND), &[]), "_rels/.rels")
    );
}

#[test]
fn a_modified_is_replaced_whole_by_the_element_with_its_own_namespaces() {
    // The start tag (its prefix, `xml:lang` and another attribute), the
    // comment, the text and the child are all replaced.
    let before = format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="{CP}" xmlns:t="{DCTERMS}"><t:modified xml:lang="en" a="1"><!--c--> old <b/></t:modified></cp:coreProperties>"#
    );
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let expected = format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="{CP}" xmlns:t="{DCTERMS}">{}</cp:coreProperties>"#,
        new_modified("2026-11-28T12:34:56Z")
    );
    assert_eq!(entry(&bytes, "docProps/core.xml").unwrap(), expected);
}

#[test]
fn an_empty_modified_is_replaced_by_the_element_with_the_date() {
    let before = format!(
        r#"<cp:coreProperties xmlns:cp="{CP}" xmlns:dcterms="{DCTERMS}"><dcterms:modified a="1"/></cp:coreProperties>"#
    );
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let expected = format!(
        r#"<cp:coreProperties xmlns:cp="{CP}" xmlns:dcterms="{DCTERMS}">{}</cp:coreProperties>"#,
        new_modified("2026-11-28T12:34:56Z")
    );
    assert_eq!(entry(&bytes, "docProps/core.xml").unwrap(), expected);
}

#[test]
fn a_core_part_without_a_modified_gets_one_before_the_end_of_the_root() {
    // `dc:creator` is an empty child of the root: nothing is written into it.
    let before = core(r#"<dc:title>Title</dc:title><dc:creator/>"#);
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let expected = before.replace(
        "</cp:coreProperties>",
        &format!(
            "{}</cp:coreProperties>",
            new_modified("2026-11-28T12:34:56Z")
        ),
    );
    assert_eq!(entry(&bytes, "docProps/core.xml").unwrap(), expected);
}

#[test]
fn an_empty_root_is_written_with_the_modified_inside() {
    let before = format!(r#"<cp:coreProperties xmlns:cp="{CP}"/>"#);
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let expected = format!(
        r#"<cp:coreProperties xmlns:cp="{CP}">{}</cp:coreProperties>"#,
        new_modified("2026-11-28T12:34:56Z")
    );
    assert_eq!(entry(&bytes, "docProps/core.xml").unwrap(), expected);
}

#[test]
fn a_modified_that_is_not_a_child_of_the_root_in_the_dcterms_namespace_is_kept() {
    let before = core(
        r#"<dc:modified>a</dc:modified><x:group xmlns:x="urn:x"><dcterms:modified>b</dcterms:modified></x:group>"#,
    );
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let after = entry(&bytes, "docProps/core.xml").unwrap();
    assert!(after.contains("<dc:modified>a</dc:modified>"), "{after}");
    assert!(
        after.contains("<dcterms:modified>b</dcterms:modified>"),
        "{after}"
    );
    assert!(after.ends_with(&format!(
        "{}</cp:coreProperties>",
        new_modified("2026-11-28T12:34:56Z")
    )));
    assert_eq!(after.matches("2026-11-28T12:34:56Z").count(), 1);
}

#[test]
fn every_modified_child_of_the_root_is_written_anew() {
    let before =
        core(r#"<dcterms:modified>a</dcterms:modified><dcterms:modified>b</dcterms:modified>"#);
    let bytes = edited(
        book(&rel(KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let after = entry(&bytes, "docProps/core.xml").unwrap();
    assert_eq!(after.matches("2026-11-28T12:34:56Z").count(), 2, "{after}");
    assert!(!after.contains(">a<") && !after.contains(">b<"), "{after}");
}

#[test]
fn a_core_part_the_older_relationship_type_names_is_found() {
    let before = core(&dates_elements(
        "2020-02-02T02:02:02Z",
        "2020-03-03T03:03:03Z",
    ));
    let bytes = edited(
        book(&rel(OLD_KIND), &[("docProps/core.xml", &before)]),
        &dates(),
    );
    let after = entry(&bytes, "docProps/core.xml").unwrap();
    assert_eq!(
        after,
        before.replace(
            &old_modified("2020-03-03T03:03:03Z"),
            &new_modified("2026-11-28T12:34:56Z")
        )
    );
}

#[test]
fn a_core_relationship_to_a_target_outside_the_package_is_refused_and_nothing_is_added() {
    // A package has at most one core properties relationship (ECMA-376-2:2021
    // §8.2), so a second one is not added next to the one that is external.
    let external = format!(
        r#"<Relationship Id="rId2" Type="{KIND}" Target="https://example.com/core.xml" TargetMode="External"/>"#
    );
    for kind in [KIND, OLD_KIND] {
        let external = external.replace(KIND, kind);
        let package = open_package(book(&external, &[]));
        let mut edit = PackageEdit::new(package);
        let error = set_core_dates(&mut edit, &dates(), &WriteLimits::default()).unwrap_err();
        assert!(
            matches!(&error, WriteError::CorePropertiesExternal { target } if target == "https://example.com/core.xml"),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "the package's core properties relationship targets https://example.com/core.xml, outside the package"
        );
        let mut diagnostics = Diagnostics::new();
        let limits = WriteLimits::default();
        let out = edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics);
        let bytes = out.unwrap().unwrap();
        assert_eq!(entry(&bytes, "docProps/core.xml"), None);
        assert_eq!(
            entry(&bytes, "_rels/.rels"),
            entry(&book(&external, &[]), "_rels/.rels")
        );
    }
}

#[test]
fn an_internal_core_relationship_after_an_external_one_is_found() {
    let external = format!(
        r#"<Relationship Id="rId3" Type="{KIND}" Target="https://example.com/core.xml" TargetMode="External"/>"#
    );
    let before = core(&dates_elements(
        "2020-02-02T02:02:02Z",
        "2020-03-03T03:03:03Z",
    ));
    let rels = format!("{external}{}", rel(KIND));
    let bytes = edited(book(&rels, &[("docProps/core.xml", &before)]), &dates());
    let after = entry(&bytes, "docProps/core.xml").unwrap();
    assert_eq!(
        after,
        before.replace(
            &old_modified("2020-03-03T03:03:03Z"),
            &new_modified("2026-11-28T12:34:56Z")
        )
    );
}

#[test]
fn a_core_part_that_cannot_be_read_is_a_diagnostic_and_nothing_is_written() {
    let before = format!(r#"<cp:coreProperties xmlns:cp="{CP}"><unclosed></cp:coreProperties>"#);
    let package = open_package(book(&rel(KIND), &[("docProps/core.xml", &before)]));
    let mut edit = PackageEdit::new(package);
    let limits = WriteLimits::default();
    set_core_dates(&mut edit, &dates(), &limits).unwrap();
    let mut diagnostics = Diagnostics::new();
    let out = edit
        .finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics)
        .unwrap();
    assert!(out.is_none());
    assert_eq!(diagnostics.records().len(), 1);
}

#[test]
fn a_core_part_the_edit_removed_cannot_be_written_anew() {
    let before = core(&dates_elements(
        "2020-02-02T02:02:02Z",
        "2020-03-03T03:03:03Z",
    ));
    let package = open_package(book(&rel(KIND), &[("docProps/core.xml", &before)]));
    let mut edit = PackageEdit::new(package);
    let name = xlsx_graft_package::PartName::parse("/docProps/core.xml").unwrap();
    edit.remove(&name).unwrap();
    // The package still has the relationship to the part, so `set_core_dates`
    // tries to replace the part and gets `PartMissing`, since the edit has
    // removed it.
    let error = set_core_dates(&mut edit, &dates(), &WriteLimits::default()).unwrap_err();
    assert!(matches!(error, WriteError::PartMissing { .. }), "{error:?}");
}

#[test]
fn built_returns_the_value_and_turns_an_err_into_part_exists_naming_the_name() {
    let error = super::built(Err::<(), _>(()), "/x").unwrap_err();
    assert!(matches!(error, WriteError::PartExists { name } if name == "/x"));
    assert_eq!(super::built(Ok::<_, ()>(1), "/x").unwrap(), 1);
}

/// A writer that fails on every write.
struct Full;

impl std::io::Write for Full {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("the disk is full"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn core_writer_returns_write_error_io_when_the_output_fails() {
    let mut writer = super::CoreWriter {
        created: text(time("2026-01-01T00:00:00")),
        modified: text(time("2026-01-01T00:00:00")),
    };
    let error = PartWriter::write(&mut writer, &mut Full).unwrap_err();
    assert!(matches!(error, WriteError::Io(_)), "{error:?}");
}

#[test]
fn the_constants_the_new_part_is_added_under_are_a_part_name_and_a_content_type() {
    assert!(xlsx_graft_package::PartName::parse(super::NEW_PART).is_ok());
    assert!(xlsx_graft_package::ContentType::parse(super::CORE_PROPERTIES_CONTENT_TYPE).is_some());
}

#[test]
fn a_core_relationship_with_no_part_to_target_makes_the_package_relationships_unknown() {
    // `Package` does not keep a relationship whose target is not a part, so
    // it says the package's relationships are not all known, and the part
    // cannot be added with a relationship.
    let dangling =
        format!(r#"<Relationship Id="rId2" Type="{KIND}" Target="docProps/missing.xml"/>"#);
    let package = open_package(book(&dangling, &[]));
    assert!(!package.relationships_known());
    let mut edit = PackageEdit::new(package);
    let error = set_core_dates(&mut edit, &dates(), &WriteLimits::default()).unwrap_err();
    assert!(
        matches!(&error, WriteError::RelationshipsUnknown { name } if name == "/_rels/.rels"),
        "{error:?}"
    );
}
