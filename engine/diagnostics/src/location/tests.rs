//! Unit tests for `Location`: which keys it serializes, and that each value
//! is echoed safely.

use super::Location;

fn json(location: &Location) -> String {
    serde_json::to_string(location).unwrap()
}

#[test]
fn an_empty_location_serializes_as_an_empty_object() {
    assert_eq!(json(&Location::default()), "{}");
}

#[test]
fn every_key_serializes_in_camel_case() {
    let location = Location::default()
        .with_entry("xl/_rels/workbook.xml.rels")
        .with_part("/xl/workbook.xml")
        .with_relationship_id("rId1")
        .with_rels_part("/xl/_rels/workbook.xml.rels")
        .with_place("B2")
        .with_defined_name("MyFn")
        .with_line(3)
        .with_pointer("/default/font/size");
    assert_eq!(
        json(&location),
        r#"{"entry":"xl/_rels/workbook.xml.rels","part":"/xl/workbook.xml","relationshipId":"rId1","relsPart":"/xl/_rels/workbook.xml.rels","place":"B2","definedName":"MyFn","line":3,"pointer":"/default/font/size"}"#
    );
}

#[test]
fn only_the_keys_set_are_serialized() {
    assert_eq!(
        json(&Location::default().with_part("/xl/workbook.xml")),
        r#"{"part":"/xl/workbook.xml"}"#
    );
}

#[test]
fn values_are_echoed() {
    let location = Location::default().with_entry("a\nb");
    assert_eq!(location.entry.unwrap().as_str(), "ab");
}

#[test]
fn an_entry_name_in_bytes_is_echoed_lossily() {
    let location = Location::default().with_entry_bytes(b"xl/\xff\nsheet.xml");
    assert_eq!(location.entry.unwrap().as_str(), "xl/\u{fffd}sheet.xml");
}

#[test]
fn a_line_and_a_pointer_serialize_alone_and_an_empty_pointer_is_kept() {
    assert_eq!(json(&Location::default().with_line(1)), r#"{"line":1}"#);
    assert_eq!(
        json(&Location::default().with_line(7).with_pointer("")),
        r#"{"line":7,"pointer":""}"#
    );
}

#[test]
fn the_pointer_is_echoed() {
    let location = Location::default().with_pointer("/a\nb");
    assert_eq!(location.pointer.unwrap().as_str(), "/ab");
}
