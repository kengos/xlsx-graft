//! Unit tests for the feed: the session reads the chunks as one input.

use super::{Done, Feed};
use xlsx_graft_host::{FailOn, WriteReport};

#[test]
fn the_session_reads_the_chunks_in_order_as_one_input() {
    let mut feed = Feed::start(|ops| {
        let mut text = String::new();
        ops.read_to_string(&mut text).unwrap();
        Done {
            report: WriteReport::io_failure(text, FailOn::Error),
            workbook: Some(vec![1]),
        }
    });
    feed.send(b"{\"op\":");
    feed.send(b"");
    feed.send(b"\"create\"}\n");
    let done = feed.finish();
    assert_eq!(done.report.error.unwrap().message, "{\"op\":\"create\"}\n");
    assert_eq!(done.workbook, Some(vec![1]));
}
