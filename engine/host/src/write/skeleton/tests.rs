//! The first pass over a line of ops: its `op` and `sheet`, and the values it
//! holds outside and inside `rows` and `columns`.

use super::{Field, Skeleton, read};

fn skeleton(text: &str) -> Skeleton {
    read(text.as_bytes()).unwrap().unwrap()
}

fn counts(text: &str) -> (usize, usize) {
    let skeleton = skeleton(text);
    (skeleton.outside, skeleton.inside)
}

#[test]
fn the_op_and_the_sheet_are_the_strings_the_line_writes() {
    let found = skeleton(r#"{"op":"rows","sheet":"S","x":1}"#);
    assert_eq!(found.op, Some(Field::Str("rows".to_owned())));
    assert_eq!(found.sheet, Some(Field::Str("S".to_owned())));
    let found = skeleton(r#"{"x":1}"#);
    assert_eq!((found.op, found.sheet), (None, None));
}

#[test]
fn an_op_or_a_sheet_that_is_not_a_string_is_another_kind_of_value() {
    for value in [
        "1",
        "-1",
        "1.5",
        "true",
        "null",
        "[]",
        r#"["a"]"#,
        r#"{"a":1}"#,
    ] {
        let found = skeleton(&format!(r#"{{"op":{value},"sheet":{value}}}"#));
        assert_eq!(found.op, Some(Field::Other), "{value}");
        assert_eq!(found.sheet, Some(Field::Other), "{value}");
    }
}

#[test]
fn a_key_that_is_written_twice_has_the_value_written_last() {
    let found = skeleton(r#"{"op":"a","op":3,"sheet":1,"sheet":"S","op":"b"}"#);
    assert_eq!(found.op, Some(Field::Str("b".to_owned())));
    assert_eq!(found.sheet, Some(Field::Str("S".to_owned())));
    let found = skeleton(r#"{"o\u0070":"x"}"#);
    assert_eq!(found.op, Some(Field::Str("x".to_owned())));
}

#[test]
fn each_value_is_counted_once_and_the_keys_and_the_line_are_not() {
    assert_eq!(counts("{}"), (0, 0));
    assert_eq!(counts(r#"{"a":1}"#), (1, 0));
    // An unsigned integer, a negative one, a float, a string, `true` and
    // `null` are 6 values; the array of `g` and its two elements are 3, and
    // the object of `h` and the object in it are 2.
    let text = r#"{"a":1,"b":-1,"c":1.5,"d":"x","e":true,"f":null,"g":[0,[]],"h":{"i":{}}}"#;
    assert_eq!(counts(text), (11, 0));
}

#[test]
fn the_values_of_rows_and_columns_are_counted_apart_from_the_others() {
    let text =
        r#"{"op":"rows","sheet":"S","rows":[{"cells":[1,2]},{}],"columns":[{"type":"a"}],"x":[1]}"#;
    // Outside: `op`, `sheet`, the array of `x` and its element. Inside: the array
    // of `rows`, a row, its `cells` and the two cells, the other row; the array
    // of `columns`, a column and its `type`.
    assert_eq!(counts(text), (4, 9));
    // The last of a key that is written twice is counted as the first is.
    assert_eq!(counts(r#"{"rows":[1],"rows":[1,2]}"#), (0, 5));
}

#[test]
fn a_line_that_is_not_an_object_is_none_and_one_that_is_not_json_is_an_error() {
    for text in [
        "[]",
        "[1,[2,{}]]",
        "1",
        "-1",
        "1.5",
        r#""x""#,
        "true",
        "null",
        " [] ",
    ] {
        assert!(read(text.as_bytes()).unwrap().is_none(), "{text}");
    }
    for text in [
        "",
        "{",
        r#"{"op":"#,
        "{} x",
        "[1,",
        "nul",
        "x",
        r#"{"a":1,}"#,
    ] {
        assert!(read(text.as_bytes()).is_err(), "{text}");
    }
}

#[test]
fn a_nesting_deeper_than_the_parser_allows_is_an_error_not_a_crash() {
    let deep = format!(r#"{{"a":{}{}}}"#, "[".repeat(200), "]".repeat(200));
    assert!(read(deep.as_bytes()).is_err());
}

#[test]
fn the_visitor_says_what_it_reads() {
    let top: &dyn serde::de::Expected = &super::Top;
    assert_eq!(top.to_string(), "an op");
}

#[test]
fn a_line_that_is_not_an_object_is_a_parser_error_not_none_for_non_utf8_bytes_a_number_out_of_range_an_unpaired_surrogate_and_too_deep_nesting()
 {
    let deep = "[".repeat(200);
    let cases: [(&[u8], usize); 4] = [
        (b"\"\xff\"", 2),
        (b"1e400", 5),
        (b"\"\\ud800\"", 8),
        (deep.as_bytes(), 128),
    ];
    for (bytes, column) in cases {
        let error = read(bytes).unwrap_err();
        assert_eq!(error.column(), column, "{bytes:?}");
    }
}
