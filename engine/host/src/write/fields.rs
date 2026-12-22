//! [`Object`]: a JSON object of an op, read key by key. Each fault is an
//! [`OpFault`] that says where in the op it is, as a JSON Pointer.

use crate::walk::camel_case;
use serde_json::{Map, Value};
use xlsx_graft_diagnostics::OpReason;

/// What is wrong with an op: the reason, the place in the op (`None` when
/// the fault is not about a place in it) and what helps, as the reason
/// defines it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OpFault {
    pub(super) reason: OpReason,
    pub(super) pointer: Option<String>,
    pub(super) hint: String,
    /// The most the reason allows, when it has one (`max` of the diagnostic).
    pub(super) max: Option<u64>,
}

impl OpFault {
    /// A fault at `pointer` of the op.
    pub(super) fn at(reason: OpReason, pointer: &str, hint: &str) -> Self {
        Self {
            reason,
            pointer: Some(pointer.to_owned()),
            hint: hint.to_owned(),
            max: None,
        }
    }

    /// This fault with `max` as the most its reason allows.
    #[must_use]
    pub(super) fn with_max(self, max: Option<u64>) -> Self {
        Self { max, ..self }
    }

    /// A fault that is about no place in the op.
    pub(super) fn bare(reason: OpReason, hint: &str) -> Self {
        Self {
            reason,
            pointer: None,
            hint: hint.to_owned(),
            max: None,
        }
    }
}

/// `key` as one token of a JSON Pointer (RFC 6901): `~` is `~0` and `/` is
/// `~1`.
pub(super) fn token(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// A JSON object and where it is in the op.
pub(super) struct Object<'v> {
    map: &'v Map<String, Value>,
    at: String,
}

impl<'v> Object<'v> {
    /// The object `value` is, the op itself; `not_object` when it is none.
    pub(super) fn root(value: &'v Value) -> Result<Self, OpFault> {
        let map = value
            .as_object()
            .ok_or_else(|| OpFault::at(OpReason::NotObject, "", ""))?;
        Ok(Self {
            map,
            at: String::new(),
        })
    }

    /// The pointer to the key `key` of this object.
    pub(super) fn child(&self, key: &str) -> String {
        format!("{}/{}", self.at, token(key))
    }

    /// The value of `key`, when there is one.
    pub(super) fn get(&self, key: &str) -> Option<&'v Value> {
        self.map.get(key)
    }

    /// A fault when the object has a key other than `known`: the first in
    /// byte order of the key names, with the camelCase spelling of it as the
    /// hint when it is written in snake_case and that is a key it takes.
    pub(super) fn only(&self, known: &[&str]) -> Result<(), OpFault> {
        match self.map.keys().find(|key| !known.contains(&key.as_str())) {
            None => Ok(()),
            Some(key) => {
                let hint = camel_case(key).filter(|camel| known.contains(&camel.as_str()));
                Err(OpFault::at(
                    OpReason::UnknownKey,
                    &self.child(key),
                    hint.as_deref().unwrap_or(""),
                ))
            }
        }
    }

    /// `found` as the value of `key`, or the `required` fault when it is
    /// `None`.
    pub(super) fn need<T>(&self, key: &str, found: Option<T>) -> Result<T, OpFault> {
        found.ok_or_else(|| OpFault::at(OpReason::Required, &self.at, key))
    }

    /// The string `key` holds, if it is there.
    pub(super) fn string(&self, key: &str) -> Result<Option<&'v str>, OpFault> {
        self.typed(key, "a string", Value::as_str)
    }

    /// The number `key` holds, if it is there, as a double.
    pub(super) fn number(&self, key: &str) -> Result<Option<f64>, OpFault> {
        self.typed(key, "a number", Value::as_f64)
    }

    /// The whole number `key` holds, if it is there: an integer of 0 or more.
    /// A number with a fraction, a number not written as a plain integer
    /// (with a decimal point or an exponent: `2.0`, `2e0`), or a negative
    /// one, is `wrong_type`; so is an integer past `u64::MAX`, which the JSON
    /// parser reads as a float.
    pub(super) fn whole(&self, key: &str) -> Result<Option<u64>, OpFault> {
        self.typed(key, "an integer", Value::as_u64)
    }

    /// The boolean `key` holds, if it is there.
    pub(super) fn boolean(&self, key: &str) -> Result<Option<bool>, OpFault> {
        self.typed(key, "a boolean", Value::as_bool)
    }

    /// The value `key` holds, if it is there, as the one of `table` that is
    /// spelled the same: `unknown_value` when it is none. The hint is the
    /// spelling the value is likely meant to be, when the value is that
    /// spelling in snake_case and `table` has it, and empty otherwise.
    pub(super) fn enumerated<T: Copy>(
        &self,
        key: &str,
        table: &[(&str, T)],
    ) -> Result<Option<T>, OpFault> {
        let Some(text) = self.string(key)? else {
            return Ok(None);
        };
        if let Some((_, found)) = table.iter().find(|(spelling, _)| *spelling == text) {
            return Ok(Some(*found));
        }
        let hint = camel_case(text).filter(|camel| table.iter().any(|(name, _)| name == camel));
        Err(OpFault::at(
            OpReason::UnknownValue,
            &self.child(key),
            hint.as_deref().unwrap_or(""),
        ))
    }

    /// The object `key` holds, if it is there.
    pub(super) fn object(&self, key: &str) -> Result<Option<Object<'v>>, OpFault> {
        let found = self.typed(key, "an object", Value::as_object)?;
        Ok(found.map(|map| Object {
            map,
            at: self.child(key),
        }))
    }

    /// The array `key` holds, if it is there.
    pub(super) fn array(&self, key: &str) -> Result<Option<&'v Vec<Value>>, OpFault> {
        self.typed(key, "an array", Value::as_array)
    }

    /// The element `index` of the array `key` of this object, `value`, as an
    /// object; `wrong_type` at the element when it is none.
    pub(super) fn element(
        &self,
        key: &str,
        index: usize,
        value: &'v Value,
    ) -> Result<Object<'v>, OpFault> {
        let at = format!("{}/{index}", self.child(key));
        match value.as_object() {
            Some(map) => Ok(Object { map, at }),
            None => Err(OpFault::at(OpReason::WrongType, &at, "an object")),
        }
    }

    /// How many keys the object has.
    pub(super) fn len(&self) -> usize {
        self.map.len()
    }

    /// What `read` makes of the value of `key`, if it is there; the
    /// `wrong_type` fault, with `expected` as the hint, when it makes
    /// nothing.
    fn typed<T>(
        &self,
        key: &str,
        expected: &str,
        read: impl FnOnce(&'v Value) -> Option<T>,
    ) -> Result<Option<T>, OpFault> {
        match self.map.get(key) {
            None => Ok(None),
            Some(value) => read(value)
                .map(Some)
                .ok_or_else(|| OpFault::at(OpReason::WrongType, &self.child(key), expected)),
        }
    }
}

#[cfg(test)]
mod tests;
