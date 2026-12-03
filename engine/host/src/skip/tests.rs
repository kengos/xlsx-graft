//! The readers of a value without building it: what each says it reads, how
//! the values of a document are counted, and a key read with an escape.

use super::{Key, KeyVisitor, Skip, top_object};
use crate::rows::JsonKind;
use serde::de::{Expected, IgnoredAny, MapAccess, Visitor};
use std::borrow::Cow;
use std::fmt;

fn says(visitor: &dyn Expected) -> String {
    visitor.to_string()
}

#[test]
fn each_reader_says_what_it_reads() {
    assert_eq!(says(&Skip::counting(&mut 0)), "a JSON value");
    assert_eq!(says(&KeyVisitor), "a key");
}

/// Reads an object's keys: whether each is a copy, and its text.
struct Keys;

impl<'de> Visitor<'de> for Keys {
    type Value = Vec<(bool, String)>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut keys = Vec::new();
        while let Some(Key(key)) = map.next_key()? {
            keys.push((matches!(key, Cow::Owned(_)), key.into_owned()));
            map.next_value::<IgnoredAny>()?;
        }
        Ok(keys)
    }
}

#[test]
fn a_key_is_borrowed_from_the_bytes_unless_it_has_an_escape() {
    let json = br#"{"rows": 1, "o\u0070": 2, "a\nb": 3}"#;
    let keys = top_object(json, Keys).unwrap().unwrap();
    assert_eq!(
        keys,
        [
            (false, "rows".to_owned()),
            (true, "op".to_owned()),
            (true, "a\nb".to_owned())
        ]
    );
}

/// Reads an object's values with `Skip`: each one's kind, and how many values
/// all of them hold.
struct Kinds;

impl<'de> Visitor<'de> for Kinds {
    type Value = (Vec<JsonKind>, usize);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("values")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let (mut kinds, mut count) = (Vec::new(), 0);
        while map.next_key::<IgnoredAny>()?.is_some() {
            kinds.push(map.next_value_seed(Skip::counting(&mut count))?);
        }
        Ok((kinds, count))
    }
}

#[test]
fn a_value_is_read_to_its_kind_and_counted_with_the_values_in_it() {
    let json = br#"{"a": 1, "b": -1, "c": 1.5, "d": "x", "e": true, "f": null, "g": [1, [2], {}], "h": {"i": 1}}"#;
    let (kinds, count) = top_object(json, Kinds).unwrap().unwrap();
    assert_eq!(
        kinds,
        [
            JsonKind::Number,
            JsonKind::Number,
            JsonKind::Number,
            JsonKind::String,
            JsonKind::Bool,
            JsonKind::Null,
            JsonKind::Array,
            JsonKind::Object,
        ]
    );
    // Six scalars, the array and the three values in it and the one in the
    // second, and the object and the value in it.
    assert_eq!(count, 6 + 1 + 3 + 1 + 1 + 1);
}

#[test]
fn a_string_is_kept_only_when_asked_for() {
    let mut text = None;
    let mut count = 0;
    let json = br#"{"a": "kept"}"#;
    struct Pick<'t>(&'t mut Option<String>, &'t mut usize);
    impl<'de> Visitor<'de> for Pick<'_> {
        type Value = ();

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a pick")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
            map.next_key::<IgnoredAny>()?;
            let skip = Skip {
                count: self.1,
                text: Some(self.0),
            };
            map.next_value_seed(skip)?;
            Ok(())
        }
    }
    top_object(json, Pick(&mut text, &mut count)).unwrap();
    assert_eq!((text.as_deref(), count), (Some("kept"), 1));
}

#[test]
fn a_document_that_is_not_an_object_is_none_and_one_that_is_not_json_is_an_error() {
    for json in ["[1,[2]]", "1", "\"x\"", "true", "null", " 1.5 "] {
        assert!(
            top_object(json.as_bytes(), Keys).unwrap().is_none(),
            "{json}"
        );
    }
    for json in ["", "{", "{} 1", "[1,", "nul"] {
        assert!(top_object(json.as_bytes(), Keys).is_err(), "{json:?}");
    }
}
