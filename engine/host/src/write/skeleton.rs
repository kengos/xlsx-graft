//! [`Skeleton`]: what the first pass over a line of ops finds, read without
//! building the line's JSON: the `op` and the `sheet` when they are strings,
//! and how many JSON values the line holds. A line is read by the first pass
//! alone until it is known to hold at most 1,024 values (or to be a `rows`
//! op), so that the memory of reading it does not grow by dozens of times its
//! bytes.

use crate::skip::{Key, Skip, top_object};
use serde::de::{MapAccess, Visitor};
use std::fmt;

/// The value of a key that the first pass keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Field {
    /// A string.
    Str(String),
    /// A value of another kind.
    Other,
}

/// A line of ops that is a JSON object, as the first pass sees it. A key that
/// the object writes twice has the value written last.
#[derive(Debug, Default)]
pub(super) struct Skeleton {
    /// The `op`; `None` when the line has none.
    pub(super) op: Option<Field>,
    /// The `sheet`; `None` when the line has none.
    pub(super) sheet: Option<Field>,
    /// How many values the line holds outside its `rows` and `columns`: each
    /// object, array, string, number, boolean and `null`, the keys not
    /// counted, and the line itself not.
    pub(super) outside: usize,
    /// How many values the values of `rows` and `columns` hold, each counted
    /// as the others are.
    pub(super) inside: usize,
}

/// Reads the line `bytes`: `Some` when it is a JSON object, `None` when it is
/// another JSON value, and the error of the parser when it is not JSON.
pub(super) fn read(bytes: &[u8]) -> Result<Option<Skeleton>, serde_json::Error> {
    top_object(bytes, Top)
}

struct Top;

impl<'de> Visitor<'de> for Top {
    type Value = Skeleton;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an op")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Skeleton, A::Error> {
        let mut skeleton = Skeleton::default();
        while let Some(Key(key)) = map.next_key()? {
            match &*key {
                "op" | "sheet" => {
                    let mut text = None;
                    let skip = Skip {
                        count: &mut skeleton.outside,
                        text: Some(&mut text),
                    };
                    map.next_value_seed(skip)?;
                    let field = text.map_or(Field::Other, Field::Str);
                    if key == "op" {
                        skeleton.op = Some(field);
                    } else {
                        skeleton.sheet = Some(field);
                    }
                }
                "rows" | "columns" => {
                    map.next_value_seed(Skip::counting(&mut skeleton.inside))?;
                }
                _ => {
                    map.next_value_seed(Skip::counting(&mut skeleton.outside))?;
                }
            }
        }
        Ok(skeleton)
    }
}

#[cfg(test)]
mod tests;
