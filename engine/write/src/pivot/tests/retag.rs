//! The rewriter `apply` gives `PackageEdit::replace`, run on its own: it
//! writes `refreshOnLoad="1"` on the root's start tag, whether the root has
//! children or not, and every other event as it came.

use crate::pivot::retag::Retag;
use crate::{PartRewriter, WriteError, WriteLimits};

/// The text `Retag` writes for `input`.
fn retag(input: &str) -> Result<String, WriteError> {
    let mut out = Vec::new();
    let mut rewriter = Retag {
        limits: WriteLimits::default(),
    };
    rewriter.rewrite(&mut input.as_bytes(), &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn an_empty_root_gets_the_attribute() {
    assert_eq!(retag("<a/>").unwrap(), r#"<a refreshOnLoad="1"/>"#);
    assert_eq!(
        retag("<a x='1' />").unwrap(),
        r#"<a x="1" refreshOnLoad="1"/>"#
    );
}

#[test]
fn only_the_root_is_changed() {
    let input = r#"<a><b refreshOnLoad="0"/><a refreshOnLoad="0"></a>text</a>"#;
    assert_eq!(
        retag(input).unwrap(),
        r#"<a refreshOnLoad="1"><b refreshOnLoad="0"/><a refreshOnLoad="0"></a>text</a>"#
    );
}

#[test]
fn a_part_that_is_not_well_formed_is_refused() {
    assert!(matches!(retag("<a><b></a>"), Err(WriteError::Invalid(_))));
}
