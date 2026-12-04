//! Unit tests for the applications and their version lists.

use super::{App, Excel, ExcelMac, GoogleSheets, LibreOffice, Numbers, OnlyOffice, Version};

/// Checks that the versions of `V` are listed oldest first, and that each
/// prints as the name `NAMES` gives it and `V::APP` lists.
fn check_versions<V: Version>() {
    assert!(
        V::ALL.windows(2).all(|pair| pair[0] < pair[1]),
        "{:?} out of order",
        V::APP
    );
    assert_eq!(V::APP.version_names(), V::NAMES);
    let printed: Vec<&str> = V::ALL.iter().map(|version| version.as_str()).collect();
    assert_eq!(printed, V::NAMES);
}

#[test]
fn each_version_type_lists_the_names_of_its_application() {
    check_versions::<Excel>();
    check_versions::<ExcelMac>();
    check_versions::<LibreOffice>();
    check_versions::<GoogleSheets>();
    check_versions::<Numbers>();
    check_versions::<OnlyOffice>();
}

#[test]
fn each_version_type_belongs_to_its_application() {
    assert_eq!(
        [
            Excel::APP,
            ExcelMac::APP,
            LibreOffice::APP,
            GoogleSheets::APP,
            Numbers::APP,
            OnlyOffice::APP
        ],
        App::ALL
    );
}

#[test]
fn excel_365_is_newer_than_every_perpetual_version() {
    assert!(Excel::V2024 < Excel::V365);
    assert!(ExcelMac::V2024 < ExcelMac::V365);
}

#[test]
fn versions_compare_as_numbers_not_as_text() {
    assert!(OnlyOffice::V9_4 < OnlyOffice::V10_0);
}

#[test]
fn only_google_sheets_has_no_versions() {
    let versionless: Vec<_> = App::ALL.iter().filter(|app| !app.has_versions()).collect();
    assert_eq!(versionless, [&App::GoogleSheets]);
}
