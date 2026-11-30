//! The rewriter on its own: a plan that names a child the part does not
//! have is refused, since the part is not the one the plan was made from.

use super::MAIN;
use crate::metadata::insert::Insert;
use crate::metadata::scan::{Change, Plan};
use crate::{PartRewriter, WriteError, WriteLimits};

/// The result of the rewriter for the plan that appends to the child `child`
/// of the cell metadata, on the part `text`.
fn rewritten(child: usize, text: &str) -> Result<Vec<u8>, WriteError> {
    let plan = Plan {
        t: 1,
        v: 0,
        types: None,
        future: None,
        cell: Some(Change::Append { child, count: None }),
    };
    let mut rewriter = Insert {
        plan,
        limits: WriteLimits::default(),
    };
    let mut out = Vec::new();
    rewriter.rewrite(&mut text.as_bytes(), &mut out)?;
    Ok(out)
}

#[test]
fn a_plan_that_names_a_child_the_part_does_not_have_is_refused() {
    let part = format!(r#"<metadata xmlns="{MAIN}"><metadataTypes/></metadata>"#);
    assert!(matches!(rewritten(5, &part), Err(WriteError::Invalid(_))));
    let empty = format!(r#"<metadata xmlns="{MAIN}"/>"#);
    assert!(matches!(rewritten(0, &empty), Err(WriteError::Invalid(_))));
}

#[test]
fn a_plan_that_names_a_child_the_part_has_writes_into_it() {
    let part = format!(r#"<metadata xmlns="{MAIN}"><a/><cellMetadata/></metadata>"#);
    let out = String::from_utf8(rewritten(1, &part).unwrap()).unwrap();
    assert_eq!(
        out,
        format!(
            r#"<metadata xmlns="{MAIN}"><a/><cellMetadata>{}</cellMetadata></metadata>"#,
            super::new_cell_bk("", 1, 0)
        )
    );
}
