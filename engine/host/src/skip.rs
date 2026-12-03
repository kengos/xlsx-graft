//! Reading a JSON value without building it: [`Skip`] reads one and counts the
//! values in it, [`Key`] reads the name of a key, and [`top_object`] runs a
//! visitor over a document that is an object. Every line of ops is first read
//! with `Skip` and `Key` (in `write/skeleton.rs`), whatever its size, so that
//! the memory of reading it does not grow by dozens of times the line's bytes,
//! as a `serde_json::Value` tree does.

use crate::rows::JsonKind;
use serde::Deserialize;
use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::borrow::Cow;
use std::fmt;

/// Reads any value and drops it: gives its kind and adds to `count` one for
/// the value and one for each value in it (an object's keys are not counted).
/// When `text` is given and the value is a string, the string is put in it.
pub(crate) struct Skip<'c> {
    pub(crate) count: &'c mut usize,
    pub(crate) text: Option<&'c mut Option<String>>,
}

impl<'c> Skip<'c> {
    /// A `Skip` that counts into `count` and keeps no text.
    pub(crate) fn counting(count: &'c mut usize) -> Self {
        Self { count, text: None }
    }
}

impl<'de> Visitor<'de> for Skip<'_> {
    type Value = JsonKind;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<JsonKind, E> {
        *self.count += 1;
        Ok(JsonKind::Bool)
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<JsonKind, E> {
        *self.count += 1;
        Ok(JsonKind::Number)
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<JsonKind, E> {
        *self.count += 1;
        Ok(JsonKind::Number)
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<JsonKind, E> {
        *self.count += 1;
        Ok(JsonKind::Number)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<JsonKind, E> {
        *self.count += 1;
        if let Some(slot) = self.text {
            *slot = Some(text.to_owned());
        }
        Ok(JsonKind::String)
    }

    fn visit_unit<E: de::Error>(self) -> Result<JsonKind, E> {
        *self.count += 1;
        Ok(JsonKind::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<JsonKind, A::Error> {
        *self.count += 1;
        while seq.next_element_seed(Skip::counting(self.count))?.is_some() {}
        Ok(JsonKind::Array)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<JsonKind, A::Error> {
        *self.count += 1;
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(Skip::counting(self.count))?;
        }
        Ok(JsonKind::Object)
    }
}

impl<'de> DeserializeSeed<'de> for Skip<'_> {
    type Value = JsonKind;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<JsonKind, D::Error> {
        deserializer.deserialize_any(self)
    }
}

/// The name of a key: the text of the line when the name has no escape, and
/// a copy of it when it has.
pub(crate) struct Key<'de>(pub(crate) Cow<'de, str>);

impl<'de> Deserialize<'de> for Key<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(KeyVisitor)
    }
}

struct KeyVisitor;

impl<'de> Visitor<'de> for KeyVisitor {
    type Value = Key<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a key")
    }

    fn visit_borrowed_str<E: de::Error>(self, text: &'de str) -> Result<Key<'de>, E> {
        Ok(Key(Cow::Borrowed(text)))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Key<'de>, E> {
        Ok(Key(Cow::Owned(text.to_owned())))
    }
}

/// Reads the JSON `json` whole: `Some` of what `visitor` makes of it when it is
/// an object, `None` when it is another JSON value (which is read, to find a
/// syntax error in it and after it), and the error of the parser when it is
/// not JSON.
pub(crate) fn top_object<'de, V: Visitor<'de>>(
    json: &'de [u8],
    visitor: V,
) -> Result<Option<V::Value>, serde_json::Error> {
    let mut parser = serde_json::Deserializer::from_slice(json);
    let first = json.iter().find(|byte| !byte.is_ascii_whitespace());
    let found = match first {
        Some(b'{') => Some(parser.deserialize_map(visitor)?),
        _ => {
            // `deserialize_any` checks the depth, the UTF-8 and the range of a
            // number as parsing into a `Value` does; `deserialize_ignored_any`
            // does not.
            parser.deserialize_any(Skip::counting(&mut 0))?;
            None
        }
    };
    parser.end()?;
    Ok(found)
}

#[cfg(test)]
mod tests;
