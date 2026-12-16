//! Unit tests for the setup of a write session: a policy that is not valid
//! is the session's result, and a valid one gives the request the session
//! runs under: the limits the policy sets and a salt from the operating
//! system's random source.

use super::WriteSetup;
use crate::input::Input;
use crate::write::{WriteLimits, write_bytes};
use serde_json::Value;
use std::io::Cursor;
use xlsx_graft_diagnostics::Limit;
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_xml::XmlLimits;

/// The result JSON `json`, parsed, without the `origin` of each diagnostic,
/// which names a line of the engine's source.
fn without_origins(json: &str) -> Value {
    let mut json: Value = serde_json::from_str(json).unwrap();
    for key in ["diagnostics", "carriedDiagnostics"] {
        for record in json[key].as_array_mut().unwrap() {
            record.as_object_mut().unwrap().remove("origin");
        }
    }
    json
}

/// The result JSON that `WriteSetup::read` gives for `policy`, which is not
/// valid.
fn refused(policy: &[u8]) -> Value {
    let report = WriteSetup::read(Input::Bytes(policy)).unwrap_err();
    without_origins(&report.to_json().unwrap())
}

/// The `policy_invalid` result of the key `key` out of range, as JSON.
/// `hint` is the range the policy key must be in, as the message gives it.
fn out_of_range(key: &str, hint: &str) -> Value {
    serde_json::from_str(&format!(
        concat!(
            r#"{{"ok":false,"failOn":"error","counts":{{"error":1,"warn":0,"notice":0}},"#,
            r#""carriedCounts":{{"error":0,"warn":0,"notice":0}},"error":null,"#,
            r#""diagnostics":[{{"code":"policy_invalid","severity":"error","message":"#,
            r#""the policy `{key}` is out of range; it must be {hint}","#,
            r#""args":{{"key":"{key}","reason":"out_of_range","hint":"{hint}"}},"#,
            r#""location":{{}},"decidedBy":null,"fix":null}}],"carriedDiagnostics":[],"#,
            r#""stylesPart":null,"sheets":[]}}"#,
        ),
        key = key,
        hint = hint,
    ))
    .unwrap()
}

#[test]
fn a_policy_that_is_not_valid_is_the_sessions_result() {
    let expected = out_of_range("maxEntryBytes", "1 to 9007199254740991");
    assert_eq!(refused(br#"{"maxEntryBytes":0}"#), expected);
}

#[test]
fn the_limits_of_a_write_session_are_out_of_range_at_0_and_past_1_gib() {
    let hint = "1 to 1073741824";
    for (policy, key) in [
        (&br#"{"partSpillBytes":0}"#[..], "partSpillBytes"),
        (&br#"{"maxOpsLineBytes":1073741825}"#[..], "maxOpsLineBytes"),
    ] {
        assert_eq!(refused(policy), out_of_range(key, hint));
    }
}

#[test]
fn a_valid_policy_gives_the_request_of_a_session() {
    let mut setup = WriteSetup::read(Input::Bytes(br#"{"failOn":"warn"}"#)).unwrap();
    let mut ops = Cursor::new(
        &b"{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}\n"[..],
    );
    let request = setup.request(&mut ops);
    assert_eq!(request.limits, WriteLimits::default());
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

#[test]
fn the_limits_the_policy_sets_are_the_limits_of_the_session() {
    let policy = concat!(
        r#"{"maxOpsLineBytes":1073741824,"partSpillBytes":16777216,"#,
        r#""maxXmlDepth":7,"maxXmlBytes":8,"maxXmlAttributes":9,"maxXmlNamespaces":10,"#,
        r#""maxXmlNamespaceBytes":11,"maxXmlEventBytes":12}"#,
    )
    .as_bytes();
    let mut setup = WriteSetup::read(Input::Bytes(policy)).unwrap();
    let mut ops = Cursor::new(&b""[..]);
    let limits = setup.request(&mut ops).limits;
    let expected = WriteLimits {
        max_line_bytes: 1_073_741_824,
        edit: xlsx_graft_write::WriteLimits {
            part_spill_bytes: 16_777_216,
            xml: XmlLimits {
                max_depth: Limit::policy_of(7),
                max_bytes: Limit::policy_of(8),
                max_attributes: Limit::policy_of(9),
                max_namespaces: Limit::policy_of(10),
                max_namespace_bytes: Limit::policy_of(11),
                max_event_bytes: Limit::policy_of(12),
            },
        },
    };
    assert_eq!(limits, expected);
}

#[test]
fn the_policys_max_ops_line_bytes_is_the_most_bytes_of_a_line_of_ops() {
    let mut setup = WriteSetup::read(Input::Bytes(br#"{"maxOpsLineBytes":40}"#)).unwrap();
    let text = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"A very long name of a sheet\"}\n",
    );
    let mut ops = Cursor::new(text.as_bytes());
    let (report, workbook) = write_bytes(setup.request(&mut ops), None, &mut MemorySpools);
    assert_eq!(workbook, None);
    assert_eq!(
        without_origins(&report.to_json().unwrap()),
        serde_json::from_str::<Value>(concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[{"code":"op_invalid","severity":"error","message":"#,
            r#""the line is longer than the 40 bytes an op may take","#,
            r#""args":{"op":"","reason":"too_large","hint":"40"},"location":{"line":2},"decidedBy":null,"fix":null}],"#,
            r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
        ))
        .unwrap()
    );
}

#[test]
fn the_salt_is_not_16_zero_bytes_and_differs_each_time() {
    let mut setup = WriteSetup::read(Input::Bytes(b"{}")).unwrap();
    let mut ops = Cursor::new(&b""[..]);
    let request = setup.request(&mut ops);
    let first = (request.salt)().unwrap();
    let second = (request.salt)().unwrap();
    assert_ne!(first, [0; 16]);
    assert_ne!(first, second);
}
