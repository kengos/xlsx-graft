//! `dynamic_array` on a metadata part that cannot be read: it is refused
//! with `MetadataUnreadable` and nothing of it is written.

use super::{Book, MAIN, XDA, excel_part, package, try_run, try_run_with};
use crate::{WriteError, WriteLimits};
use xlsx_graft_diagnostics::Limit;
use xlsx_graft_xml::XmlLimits;

/// The name of the part the tests build.
const NAME: &str = "/xl/metadata.xml";

/// Whether the call on a workbook whose metadata part holds `text` fails with
/// `MetadataUnreadable` for the part.
fn refused(text: &str) -> bool {
    let error = try_run(Book::with(text).zip()).err();
    matches!(error, Some(WriteError::MetadataUnreadable { name }) if name == NAME)
}

#[test]
fn xml_that_is_not_well_formed_is_unreadable() {
    assert!(refused(&format!(
        r#"<metadata xmlns="{MAIN}"><metadataTypes></metadata>"#
    )));
    assert!(refused(""));
}

#[test]
fn a_root_that_is_not_metadata_of_the_main_namespace_is_unreadable() {
    assert!(refused(&format!(r#"<workbook xmlns="{MAIN}"/>"#)));
    assert!(refused(&format!(r#"<metadata xmlns="{XDA}"/>"#)));
    assert!(refused("<metadata/>"));
}

#[test]
fn a_part_over_the_xml_limits_is_unreadable() {
    let limits = WriteLimits {
        xml: XmlLimits {
            max_depth: Limit::default_of(3),
            ..XmlLimits::default()
        },
        ..WriteLimits::default()
    };
    let package = package(Book::with(&excel_part()).zip());
    let error = try_run_with(package, &limits).err();
    assert!(matches!(error, Some(WriteError::MetadataUnreadable { name }) if name == NAME));
}

/// The zip of a workbook whose metadata part is `excel_part`, with `change`
/// applied to its bytes.
fn damaged(change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = Book::with(&excel_part()).zip();
    change(&mut bytes);
    bytes
}

#[test]
fn a_part_whose_zip_entry_is_damaged_is_unreadable() {
    // The stored bytes no longer match the CRC-32 the entry gives.
    let bytes = damaged(|bytes| {
        let at = (0..bytes.len())
            .find(|&at| bytes[at..].starts_with(b"120000"))
            .unwrap();
        bytes[at] = b'2';
    });
    let error = try_run(bytes).err();
    assert!(matches!(error, Some(WriteError::MetadataUnreadable { name }) if name == NAME));
}

#[test]
fn a_part_whose_zip_entry_cannot_be_opened_is_unreadable() {
    let bytes = damaged(|bytes| {
        let name = b"xl/metadata.xml";
        let local = (0..bytes.len())
            .find(|&at| {
                bytes[at..].starts_with(b"PK\x03\x04")
                    && bytes
                        .get(at + 30..)
                        .is_some_and(|rest| rest.starts_with(name))
            })
            .unwrap();
        let central = (0..bytes.len())
            .find(|&at| {
                bytes[at..].starts_with(b"PK\x01\x02")
                    && bytes
                        .get(at + 46..)
                        .is_some_and(|rest| rest.starts_with(name))
            })
            .unwrap();
        // Compression method 14 (LZMA), which the zip reader does not read.
        bytes[local + 8] = 14;
        bytes[central + 10] = 14;
    });
    let error = try_run(bytes).err();
    assert!(matches!(error, Some(WriteError::MetadataUnreadable { name }) if name == NAME));
}
