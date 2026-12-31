//! `io` and `io_quoting`: when there is a `detail`, for any text.

use super::super::Failure;
use proptest::prelude::*;

/// The sentence the tests make of a text.
fn say(text: &str) -> String {
    format!("the file {text} is gone")
}

#[test]
fn a_sentence_that_quotes_nothing_has_no_detail() {
    let failure = Failure::io("it failed".to_owned());
    assert_eq!(failure.code, "io");
    assert_eq!(
        (failure.message.as_str(), failure.detail),
        ("it failed", None)
    );
}

/// Asserts that the sentence of `text` quotes it as `quoted`, and is whole in
/// `detail` when `cut`.
fn assert_quoted(text: &str, quoted: &str, cut: bool) {
    let failure = Failure::io_quoting(text, say);
    assert_eq!(failure.code, "io");
    assert_eq!(failure.message, say(quoted));
    assert_eq!(failure.detail, cut.then(|| say(text)));
}

#[test]
fn a_text_is_whole_in_the_detail_when_the_message_quotes_less() {
    let fits = "é".repeat(200);
    assert_quoted("", "", false);
    assert_quoted("a", "a", false);
    assert_quoted(&fits, &fits, false);
    assert_quoted(&format!("{fits}é"), &format!("{fits}…"), true);
    assert_quoted("a\nb", "ab", true);
    assert_quoted("a\u{202e}b", "ab", true);
}

proptest! {
    #[test]
    fn the_message_is_one_short_line_and_nothing_is_lost(
        text in prop_oneof!["\\PC{0,240}", any::<String>(), "(a|\n|\u{202e}|é){150,250}"],
    ) {
        let failure = Failure::io_quoting(&text, say);
        prop_assert!(!failure.message.contains(char::is_control));
        prop_assert!(failure.message.chars().count() <= say("").chars().count() + 201);
        let whole = say(&text);
        prop_assert_eq!(failure.detail.as_ref().unwrap_or(&failure.message), &whole);
        prop_assert_ne!(failure.detail, Some(failure.message));
    }
}
