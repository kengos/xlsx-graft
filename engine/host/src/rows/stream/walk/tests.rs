//! What each visitor of the rows says it reads.

use super::{RowsArray, Top, Walk};
use crate::rows::Lookups;
use serde::de::Expected;

fn says(visitor: &dyn Expected) -> String {
    visitor.to_string()
}

#[test]
fn each_visitor_says_what_it_reads() {
    let mut walk = Walk {
        columns: &[],
        lookups: &Lookups { style: &|_| None },
        previous: 0,
        index: 0,
        push: &mut |_| Ok::<(), ()>(()),
        fault: None,
    };
    let top = Top {
        walk: &mut walk,
        target: 1,
    };
    assert_eq!(says(&top), "a batch of rows");
    let array = RowsArray { walk: top.walk };
    assert_eq!(says(&array), "an array of rows");
}
