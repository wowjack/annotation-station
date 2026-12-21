//! Conversion of files from older versions to the current one (FORMATS §1.2).
//!
//! A file of an older version is read as a JSON value, checked against the members its own
//! version had, and passed through every step of its kind newer than its version, in order.
//! Each step turns one version into the next and says what it could not carry over. The
//! result is then parsed like a file of the current version. Adding a version means adding
//! one step; the parsers only ever know the current shape.

pub(crate) mod coder;
pub(crate) mod project;

use std::fmt;

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::version::{FORMAT_VERSION, FileVersion};
use crate::error::{CoreError, Result};

/// The members of a file, by name.
pub(crate) type Members = Map<String, Value>;

/// One version to the next. It records in `losses` whatever it drops.
pub(crate) struct Step {
    /// The version it converts to; it runs on files older than that.
    pub to: FileVersion,
    pub run: fn(&mut Members, &mut Vec<String>) -> Result<()>,
}

/// How one kind of file is brought to the current version.
pub(crate) struct Conversion {
    /// The highest number this kind of file had before 2.0.
    pub last_legacy: u64,
    /// Refuses members that the file's own version did not have, before any step runs.
    pub check: Option<fn(&Members, FileVersion) -> Result<()>>,
    /// Oldest first.
    pub steps: &'static [Step],
}

/// For kinds of file whose shape has never changed.
pub(crate) const NONE: Conversion = Conversion {
    last_legacy: 1,
    check: None,
    steps: &[],
};

impl Conversion {
    /// Whether a file of `version` is not simply a file of the current version.
    pub fn applies(&self, version: FileVersion) -> bool {
        let legacy = matches!(version, FileVersion::Legacy(_));
        version < FORMAT_VERSION
            && (self.steps.iter().any(|s| s.to > version) || legacy && self.check.is_some())
    }

    /// The file as a value of the current version, and what converting it lost.
    pub fn run(&self, bytes: &[u8], version: FileVersion) -> Result<(Value, Vec<String>)> {
        let StrictValue(mut value) =
            serde_json::from_slice(bytes).map_err(|e| CoreError::invalid_file(e.to_string()))?;
        let members = value
            .as_object_mut()
            .ok_or_else(|| CoreError::invalid_file("expected a JSON object"))?;
        if let Some(check) = self.check {
            check(members, version)?;
        }
        let mut losses = Vec::new();
        for step in self.steps.iter().filter(|s| s.to > version) {
            (step.run)(members, &mut losses)?;
        }
        members.insert(
            "version".to_owned(),
            Value::String(FORMAT_VERSION.to_string()),
        );
        Ok((value, losses))
    }
}

/// Removes a member that may be absent but, if present, must not be `null`.
pub(crate) fn take(members: &mut Members, name: &str) -> Result<Option<Value>> {
    match members.remove(name) {
        Some(Value::Null) => Err(CoreError::invalid_file(format!(
            "`{name}` must not be null"
        ))),
        other => Ok(other),
    }
}

/// Reads a value of a type of the current version out of an older file.
pub(crate) fn typed<T: serde::de::DeserializeOwned>(what: &str, value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|e| CoreError::invalid_file(format!("{what}: {e}")))
}

/// A JSON value in which no object repeats a member: `serde_json::Value` keeps the last
/// one, but every file format refuses repeats (FORMATS §1.2).
struct StrictValue(Value);

impl<'de> Deserialize<'de> for StrictValue {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor).map(StrictValue)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }

    fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }

    fn visit_f64<E>(self, v: f64) -> std::result::Result<Value, E> {
        Ok(serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number))
    }

    fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> std::result::Result<Value, E> {
        Ok(Value::String(v))
    }

    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(StrictValue(item)) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Value, A::Error> {
        let mut members = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let StrictValue(item) = map.next_value()?;
            if members.contains_key(&key) {
                return Err(serde::de::Error::custom(format!(
                    "the key {:?} appears twice",
                    crate::ids::truncate(&key)
                )));
            }
            members.insert(key, item);
        }
        Ok(Value::Object(members))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_members_are_refused_at_any_depth() {
        for bytes in [r#"{"a":1,"a":2}"#, r#"{"a":{"b":[{"c":1,"c":1}]}}"#] {
            let err = serde_json::from_str::<StrictValue>(bytes).err().unwrap();
            assert!(err.to_string().contains("appears twice"), "{err}");
        }
        let StrictValue(v) = serde_json::from_str(r#"{"a":[1,-2,0.5,"x",null,true,{}]}"#).unwrap();
        assert_eq!(v, serde_json::json!({"a":[1,-2,0.5,"x",null,true,{}]}));
    }
}
