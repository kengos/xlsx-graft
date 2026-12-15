//! Unit tests for the setup of a write session: a policy that is not valid
//! is the session's result, and a valid one gives the request the session
//! runs under.

use super::WriteSetup;
use crate::input::Input;
use crate::write::{WriteLimits, write_bytes};
use std::io::Cursor;
use xlsx_graft_spool::MemorySpools;

#[test]
fn a_policy_that_is_not_valid_is_the_sessions_result() {
    let report = WriteSetup::read(Input::Bytes(br#"{"maxEntryBytes":0}"#)).unwrap_err();
    let mut json: serde_json::Value = serde_json::from_str(&report.to_json().unwrap()).unwrap();
    // The `origin` names a line of the engine's source.
    for record in json["diagnostics"].as_array_mut().unwrap() {
        record.as_object_mut().unwrap().remove("origin");
    }
    let expected: serde_json::Value = serde_json::from_str(concat!(
        r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
        r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
        r#""diagnostics":[{"code":"policy_invalid","severity":"error","message":"#,
        r#""the policy `maxEntryBytes` is out of range; it must be 1 to 9007199254740991","#,
        r#""args":{"key":"maxEntryBytes","reason":"out_of_range","hint":"1 to 9007199254740991"},"#,
        r#""location":{},"decidedBy":null,"fix":null}],"carriedDiagnostics":[],"#,
        r#""stylesPart":null,"sheets":[]}"#,
    ))
    .unwrap();
    assert_eq!(json, expected);
}

#[test]
fn a_valid_policy_gives_the_request_of_a_session() {
    let mut setup = WriteSetup::read(Input::Bytes(br#"{"failOn":"warn"}"#)).unwrap();
    let mut ops = Cursor::new(
        &b"{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}\n"[..],
    );
    let request = setup.request(&mut ops);
    assert_eq!(request.limits, WriteLimits::default());
    assert_eq!((request.salt)().unwrap(), [0; 16]);
    let (report, workbook) = write_bytes(request, None, &mut MemorySpools);
    assert!(workbook.is_some());
    assert_eq!(
        report.to_json().unwrap(),
        concat!(
            r#"{"ok":true,"failOn":"warn","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"#,
            r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
            r#""sheets":[{"name":"A","added":true,"firstRow":null,"lastRow":null,"rowsOp":null}]}"#,
        )
    );
}
