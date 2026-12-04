//! Unit tests for the kinds of danger, each with a stable name and a
//! reason in English of its own, and for building a scheduled denial.

use super::{Danger, Scheduled};
use std::collections::HashSet;

#[test]
fn every_kind_of_danger_has_a_name_of_lowercase_letters_and_underscores_of_its_own() {
    // The spelling of each name is fixed by
    // `every_kind_of_danger_is_written_under_its_published_name` in
    // xlsx-graft-host, which writes the name as `safety.danger`.
    let mut seen = HashSet::new();
    for &danger in Danger::ALL {
        let name = danger.as_str();
        assert!(
            name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
            "{name}"
        );
        assert!(seen.insert(name), "{name} is given twice");
    }
}

#[test]
fn every_kind_of_danger_has_a_reason_of_its_own() {
    let mut seen = HashSet::new();
    for &danger in Danger::ALL {
        let reason = danger.reason();
        assert!(
            reason.starts_with(|c: char| c.is_ascii_lowercase()),
            "{reason}"
        );
        assert!(!reason.ends_with('.'), "{reason}");
        assert!(seen.insert(reason), "{reason} is given twice");
    }
}

#[test]
fn every_kind_of_danger_is_in_the_list_of_all_once() {
    // The match below names every kind: a kind added to Danger stops this
    // test from compiling until the match has an arm for the kind, and
    // Danger::ALL must hold the kind at the index the arm gives.
    let place = |danger: Danger| match danger {
        Danger::Network => 0,
        Danger::ExternalData => 1,
        Danger::ExternalCode => 2,
        Danger::MachineInfo => 3,
        Danger::OpensLink => 4,
    };
    let places: Vec<usize> = Danger::ALL.iter().map(|&danger| place(danger)).collect();
    assert_eq!(places, [0, 1, 2, 3, 4]);
}

#[test]
fn a_scheduled_denial_built_by_new_holds_the_version_and_the_kind_given() {
    let scheduled = Scheduled::new("0.5.0", Danger::Network);
    assert_eq!(scheduled.from, "0.5.0");
    assert_eq!(scheduled.danger, Danger::Network);
}
