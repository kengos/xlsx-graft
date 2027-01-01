//! What a document that is made to harm its reader's screen or report cannot
//! do: its text is stripped and cut, and the diagnostics are bounded.

use super::{printed, refused_params};
use serde_json::json;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_template::{Data, DataLimits, DataSource};

#[test]
fn a_long_key_with_control_and_bidirectional_characters_is_stripped_and_cut() {
    let params = format!("\"\\e[31m\\u202E{}\": .nan", "k".repeat(300));
    let diagnostics = refused_params(&params, &DataLimits::default());
    assert_eq!(
        diagnostics[0]["args"]["key"],
        json!(format!("[31m{}…", "k".repeat(196)))
    );
    assert_eq!(diagnostics[0]["args"]["reason"], "non_finite");
}

#[test]
fn the_words_of_the_reader_that_quote_the_document_are_stripped_too() {
    let twice = "\"a\\e[31m\\u202Eb\": 1";
    let diagnostics = refused_params(&format!("{twice}\n{twice}\n"), &DataLimits::default());
    assert_eq!(
        diagnostics[0]["args"]["detail"],
        "the key `a[31mb` appears twice in one mapping"
    );
}

#[test]
fn diagnostics_past_the_most_that_are_listed_are_counted() {
    let mut diagnostics = Diagnostics::with_limit(Limit::policy_of(1));
    let source = DataSource {
        definitions: Some(b"\xFF"),
        params: b"\xFF",
    };
    let data = Data::read(source, &DataLimits::default(), &mut diagnostics);
    assert!(data.is_none());
    let printed = printed(diagnostics);
    assert_eq!(printed.as_array().unwrap().len(), 2);
    assert_eq!(printed[0]["code"], "definitions_invalid");
    assert_eq!(printed[1]["code"], "diagnostics_truncated");
    assert_eq!(
        printed[1]["args"],
        json!({"dropped": 1, "droppedErrors": 1, "limit": 1})
    );
}
