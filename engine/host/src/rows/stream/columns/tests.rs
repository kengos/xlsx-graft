//! What each visitor of the columns says it reads.

use super::{ListVisitor, Top};
use serde::de::Expected;

fn says(visitor: &dyn Expected) -> String {
    visitor.to_string()
}

#[test]
fn each_visitor_says_what_it_reads() {
    assert_eq!(says(&Top { target: 1 }), "a batch of rows");
    assert_eq!(says(&ListVisitor), "an array of columns");
}
