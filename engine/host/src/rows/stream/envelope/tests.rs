//! What the visitor of the keys of a batch says it reads.

use super::Scan;
use serde::de::Expected;

#[test]
fn the_visitor_says_what_it_reads() {
    let scan: &dyn Expected = &Scan { extra: &[] };
    assert_eq!(scan.to_string(), "a batch of rows");
}
