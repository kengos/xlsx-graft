//! Unit tests for the messages, the rule and the fix of the codes of
//! definitions.yml and params.json: one sentence for each reason and each
//! place, and the policy key that decides each limit.

use crate::{DataDocument, DataLimit, DataReason, DecidedBy, Echo, Fix, Limit, OptionalNumber};

/// The message of params that cannot be read for `reason` at `key`, on
/// `line` when it is known.
fn invalid(key: &str, reason: DataReason, line: Option<u64>) -> String {
    DataDocument::Params.invalid_message(
        &Echo::new(key),
        reason,
        &Echo::new("what is wrong"),
        OptionalNumber(line),
        OptionalNumber(line.map(|_| 7)),
    )
}

#[test]
fn a_document_that_is_no_text_or_no_object_has_a_sentence_with_no_detail() {
    assert_eq!(
        invalid("", DataReason::NotUtf8, None),
        "the params are not UTF-8"
    );
    assert_eq!(
        invalid("", DataReason::NotObject, None),
        "the params are not an object of keys and values"
    );
}

#[test]
fn every_other_reason_says_the_place_and_the_detail() {
    for reason in [
        DataReason::Malformed,
        DataReason::NonFinite,
        DataReason::NotAllowed,
        DataReason::OverLimit,
    ] {
        assert_eq!(
            invalid("a.b", reason, Some(3)),
            "the params cannot be read (line 3, column 7): what is wrong"
        );
        assert_eq!(
            invalid("a.b", reason, None),
            "the params cannot be read at `a.b`: what is wrong"
        );
        assert_eq!(
            invalid("", reason, None),
            "the params cannot be read: what is wrong"
        );
    }
}

#[test]
fn the_messages_name_the_document() {
    let none = OptionalNumber(None);
    let (key, detail) = (Echo::new("a"), Echo::new("what is wrong"));
    let definitions = DataDocument::Definitions;
    assert_eq!(
        definitions.invalid_message(&key, DataReason::NotUtf8, &detail, none, none),
        "the definitions are not UTF-8"
    );
    assert_eq!(
        definitions.too_large_message(9, Limit::default_of(8)),
        "the definitions are 9 bytes; the limit is 8"
    );
    assert_eq!(
        definitions.limit_message(&key, &detail, none, none),
        "the definitions are over a limit at `a`: what is wrong"
    );
}

#[test]
fn each_limit_is_decided_and_fixed_by_its_policy_key() {
    let keys = |document: DataDocument| -> Vec<(String, &'static str)> {
        let limit = Limit::policy_of(8);
        DataLimit::ALL
            .iter()
            .map(|&exceeded| {
                let DecidedBy::Limit { name, value, .. } = document.decided_by(exceeded, limit)
                else {
                    panic!("{exceeded} is not decided by a limit");
                };
                assert_eq!(value, 8);
                assert_eq!(
                    document.fix(exceeded, 9),
                    Fix::policy(format!("{name}: 9")),
                    "{exceeded}"
                );
                (exceeded.to_string(), name)
            })
            .collect()
    };
    let expected = |size: &'static str| {
        [
            ("depth", "maxInputDepth"),
            ("nodes", "maxInputNodes"),
            ("alias_events", "maxInputAliasEvents"),
            ("text_bytes", size),
            ("anchored_text_bytes", size),
            ("anchored_values", "maxInputAliasEvents"),
            ("schema_depth", "maxSchemaDepth"),
            ("schema_nodes", "maxSchemaNodes"),
            ("enum_values", "maxSchemaEnumValues"),
            ("display_formats", "maxSchemaDisplayFormats"),
            ("key_path", "maxSchemaKeyPathChars"),
        ]
        .map(|(exceeded, key)| (exceeded.to_string(), key))
    };
    assert_eq!(
        keys(DataDocument::Definitions),
        expected("maxDefinitionsBytes")
    );
    assert_eq!(keys(DataDocument::Params), expected("maxParamsBytes"));
}
