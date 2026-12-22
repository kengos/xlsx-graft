//! `Object` and `OpFault`: the faults of an op's keys, each with where in the
//! op it is.

use super::{Object, OpFault, token};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;

fn fault(reason: OpReason, pointer: &str, hint: &str) -> OpFault {
    OpFault::at(reason, pointer, hint)
}

#[test]
fn a_pointer_token_escapes_tilde_and_slash() {
    assert_eq!(token("a"), "a");
    assert_eq!(token("a/b~c"), "a~1b~0c");
    assert_eq!(token("~1"), "~01");
}

#[test]
fn an_op_that_is_not_a_json_object_is_a_fault_of_the_whole_op() {
    let value = json!([1]);
    assert_eq!(
        Object::root(&value).err(),
        Some(fault(OpReason::NotObject, "", ""))
    );
}

#[test]
fn a_fault_without_a_place_has_no_pointer() {
    let bare = OpFault::bare(OpReason::MissingSave, "");
    assert_eq!(bare.pointer, None);
    assert_eq!(
        fault(OpReason::MissingSave, "", "").pointer.as_deref(),
        Some("")
    );
}

#[test]
fn the_pointer_to_a_key_escapes_it_and_follows_the_place_of_its_object() {
    let value = json!({"a/b": {"c~": {}}});
    let root = Object::root(&value).unwrap();
    assert_eq!(root.child("a/b"), "/a~1b");
    let inner = root.object("a/b").unwrap().unwrap();
    assert_eq!(inner.child("c~"), "/a~1b/c~0");
}

#[test]
fn the_first_key_the_op_does_not_take_is_a_fault_with_the_key_it_may_mean() {
    let known = ["op", "rowHeight"];
    let check = |value: Value| Object::root(&value).unwrap().only(&known);
    assert_eq!(check(json!({"op": 1, "rowHeight": 1})), Ok(()));
    assert_eq!(
        check(json!({"zeta": 1, "alpha": 1})),
        Err(fault(OpReason::UnknownKey, "/alpha", ""))
    );
    assert_eq!(
        check(json!({"row_height": 1})),
        Err(fault(OpReason::UnknownKey, "/row_height", "rowHeight"))
    );
    assert_eq!(
        check(json!({"max_xml_depth": 1})),
        Err(fault(OpReason::UnknownKey, "/max_xml_depth", ""))
    );
    assert_eq!(
        check(json!({"rowHeigth": 1})),
        Err(fault(OpReason::UnknownKey, "/rowHeigth", ""))
    );
}

#[test]
fn a_required_value_that_is_missing_is_a_fault_at_its_object() {
    let value = json!({"font": {}});
    let root = Object::root(&value).unwrap();
    assert_eq!(root.need("op", Some(1)), Ok(1));
    assert_eq!(
        root.need::<u8>("op", None),
        Err(fault(OpReason::Required, "", "op"))
    );
    let font = root.object("font").unwrap().unwrap();
    assert_eq!(
        font.need::<u8>("name", None),
        Err(fault(OpReason::Required, "/font", "name"))
    );
}

#[test]
fn a_value_of_the_wrong_type_is_a_fault_that_says_the_type() {
    let value = json!({"s": "x", "n": 1.5, "o": {}, "bad": null});
    let root = Object::root(&value).unwrap();
    assert_eq!(root.string("s"), Ok(Some("x")));
    assert_eq!(root.string("missing"), Ok(None));
    assert_eq!(root.number("n"), Ok(Some(1.5)));
    assert_eq!(root.number("missing"), Ok(None));
    assert!(root.object("o").unwrap().is_some());
    assert!(root.object("missing").unwrap().is_none());
    assert_eq!(
        root.string("n"),
        Err(fault(OpReason::WrongType, "/n", "a string"))
    );
    assert_eq!(
        root.number("s").err(),
        Some(fault(OpReason::WrongType, "/s", "a number"))
    );
    assert_eq!(
        root.object("bad").err(),
        Some(fault(OpReason::WrongType, "/bad", "an object"))
    );
}

#[test]
fn a_whole_number_is_an_integer_of_0_or_more() {
    let value = json!({"n": 3, "zero": 0, "neg": -1, "frac": 1.5, "text": "1", "big": 18446744073709551615u64});
    let root = Object::root(&value).unwrap();
    assert_eq!(root.whole("n"), Ok(Some(3)));
    assert_eq!(root.whole("zero"), Ok(Some(0)));
    assert_eq!(root.whole("big"), Ok(Some(u64::MAX)));
    assert_eq!(root.whole("missing"), Ok(None));
    for key in ["neg", "frac", "text"] {
        assert_eq!(
            root.whole(key),
            Err(fault(OpReason::WrongType, &format!("/{key}"), "an integer")),
            "{key}"
        );
    }
}

#[test]
fn a_boolean_is_true_or_false_and_nothing_else() {
    let value = json!({"t": true, "f": false, "n": 1, "s": "true"});
    let root = Object::root(&value).unwrap();
    assert_eq!(root.boolean("t"), Ok(Some(true)));
    assert_eq!(root.boolean("f"), Ok(Some(false)));
    assert_eq!(root.boolean("missing"), Ok(None));
    for key in ["n", "s"] {
        assert_eq!(
            root.boolean(key),
            Err(fault(OpReason::WrongType, &format!("/{key}"), "a boolean")),
            "{key}"
        );
    }
}

#[test]
fn an_enumerated_value_is_one_of_the_table_and_a_snake_case_spelling_of_one_is_hinted() {
    let table = [("visible", 1), ("veryHidden", 2)];
    let value =
        json!({"a": "visible", "b": "very_hidden", "c": "other_one", "d": "Visible", "e": 3});
    let root = Object::root(&value).unwrap();
    assert_eq!(root.enumerated("a", &table), Ok(Some(1)));
    assert_eq!(root.enumerated("missing", &table), Ok(None));
    assert_eq!(
        root.enumerated("b", &table),
        Err(fault(OpReason::UnknownValue, "/b", "veryHidden"))
    );
    assert_eq!(
        root.enumerated("c", &table),
        Err(fault(OpReason::UnknownValue, "/c", ""))
    );
    assert_eq!(
        root.enumerated("d", &table),
        Err(fault(OpReason::UnknownValue, "/d", ""))
    );
    assert_eq!(
        root.enumerated("e", &table),
        Err(fault(OpReason::WrongType, "/e", "a string"))
    );
}

#[test]
fn an_array_is_read_and_an_element_is_an_object_at_its_own_place() {
    let value = json!({"points": [{"type": "min"}, 5], "other": {"x": [{}]}, "text": "a"});
    let root = Object::root(&value).unwrap();
    let points = root.array("points").unwrap().unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(root.array("missing"), Ok(None));
    assert_eq!(
        root.array("text"),
        Err(fault(OpReason::WrongType, "/text", "an array"))
    );
    let first = root.element("points", 0, &points[0]).unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first.child("type"), "/points/0/type");
    assert_eq!(
        root.element("points", 1, &points[1]).err(),
        Some(fault(OpReason::WrongType, "/points/1", "an object"))
    );
    let nested = root.object("other").unwrap().unwrap();
    let inner = nested.array("x").unwrap().unwrap();
    assert_eq!(
        nested.element("x", 0, &inner[0]).unwrap().child("k"),
        "/other/x/0/k"
    );
}
