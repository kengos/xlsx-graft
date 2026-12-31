//! The names of the parts an edit adds: the least free number, and a media
//! type and a path that are refused.

use super::{NumberedNames, media, part_name};
use crate::WriteError;

/// The first three names of `/xl/tables/table<N>.xml` when `taken` are the
/// keys taken.
fn names(taken: &[&str]) -> Vec<String> {
    let taken = taken.iter().map(|key| (*key).to_owned()).collect();
    let mut names = NumberedNames::new("/xl", "tables/table", taken);
    (0..3)
        .map(|_| names.next_name().unwrap().to_string())
        .collect()
}

#[test]
fn each_name_has_the_least_number_that_no_part_relationships_part_or_folder_takes() {
    let all = |numbers: [u8; 3]| numbers.map(|n| format!("/xl/tables/table{n}.xml"));
    assert_eq!(names(&[]), all([1, 2, 3]));
    assert_eq!(
        names(&["/xl/tables/table2.xml", "/xl/tables/table10.xml"]),
        all([1, 3, 4])
    );
    assert_eq!(names(&["/xl/tables/_rels/table1.xml.rels"]), all([2, 3, 4]));
    assert_eq!(names(&["/xl/tables/table1.xml/a.xml"]), all([2, 3, 4]));
    assert_eq!(names(&["/xl/tables/table1.xmlx"]), all([1, 2, 3]));
}

#[test]
fn a_media_type_the_package_cannot_hold_is_refused() {
    assert!(media("application/xml").is_ok());
    assert!(matches!(
        media("not a media type"),
        Err(WriteError::PartExists { name }) if name == "not a media type"
    ));
}

#[test]
fn a_path_that_is_no_part_name_is_refused() {
    assert!(part_name("/xl/worksheets/sheet1.xml").is_ok());
    assert!(matches!(
        part_name("xl/no-slash.xml"),
        Err(WriteError::PartExists { name }) if name == "xl/no-slash.xml"
    ));
}
