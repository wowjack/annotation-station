//! JSON helpers shared by the file formats.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserializer, Error, MapAccess, Visitor};
use serde::{Deserialize, Serialize};

use super::FORMAT_VERSION;

/// For `deserialize_with` on a required field: unlike the derived behavior for `Option`
/// fields, a missing member is an error.
pub(crate) fn exactly<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    T::deserialize(d)
}

/// For an `Option<Option<T>>` request member with `#[serde(default)]`: absent is `None`
/// ("leave as is"), `null` is `Some(None)`, a value is `Some(Some(v))`.
pub(crate) fn double_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// The canonical bytes of a value (FORMATS §1.5): no insignificant whitespace, object members in
/// byte order of their keys.
pub fn canonical<T: Serialize>(value: &T) -> String {
    // Serializing the core's own types to a JSON value cannot fail: every map key is a
    // string and no type has a fallible `Serialize`.
    serde_json::to_value(value).unwrap_or_default().to_string()
}

/// JSON on one line with `", "` and `": "` separators and members in the order of their
/// type, for files that people read.
pub(crate) fn spaced<T: Serialize>(value: &T) -> String {
    use std::io::{self, Write};

    struct Spaced;
    impl serde_json::ser::Formatter for Spaced {
        fn begin_array_value<W: ?Sized + Write>(
            &mut self,
            w: &mut W,
            first: bool,
        ) -> io::Result<()> {
            if first { Ok(()) } else { w.write_all(b", ") }
        }
        fn begin_object_key<W: ?Sized + Write>(
            &mut self,
            w: &mut W,
            first: bool,
        ) -> io::Result<()> {
            if first { Ok(()) } else { w.write_all(b", ") }
        }
        fn begin_object_value<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
            w.write_all(b": ")
        }
    }

    let mut out = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, Spaced);
    // Cannot fail, as in `canonical`; writing to memory cannot either.
    let _ = value.serialize(&mut serializer);
    String::from_utf8_lossy(&out).into_owned()
}

/// How the members of a file are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// Values in canonical form, and nothing indented (FORMATS §1.5).
    Canonical,
    /// For people to read.
    Indented,
}

/// Writes the members of an object or the items of a list, each on a line of its own.
pub(crate) struct Lines<'a> {
    out: &'a mut String,
    layout: Layout,
    depth: usize,
    any: bool,
}

impl Lines<'_> {
    /// Writes what `lines` does between these two, on the lines after `open`. If that is nothing,
    /// `close` comes right after it.
    fn within(&mut self, open: char, close: char, lines: impl FnOnce(&mut Lines)) {
        self.out.push(open);
        let mut inner = Lines {
            out: self.out,
            depth: self.depth + 1,
            any: false,
            ..*self
        };
        lines(&mut inner);
        if inner.any {
            self.new_line();
        }
        self.out.push(close);
    }

    fn new_line(&mut self) {
        self.out.push('\n');
        if self.layout == Layout::Indented {
            self.out.push_str(&"  ".repeat(self.depth));
        }
    }

    fn next(&mut self) {
        if std::mem::replace(&mut self.any, true) {
            self.out.push(',');
        }
        self.new_line();
    }

    fn name(&mut self, name: &str) {
        self.next();
        self.out.push_str(&canonical(&name));
        self.out.push_str(": ");
    }

    /// An item of a list.
    pub fn item(&mut self, value: &impl Serialize) {
        self.next();
        self.value(value);
    }

    /// An item that is an object on one line, but for its last member: a list with its items on the
    /// lines that follow.
    pub fn item_with(
        &mut self,
        object: &impl Serialize,
        name: &str,
        items: impl FnOnce(&mut Lines),
    ) {
        self.item(object);
        self.out.pop();
        self.out.push_str(&format!(", {}: ", canonical(&name)));
        self.within('[', ']', items);
        self.out.push('}');
    }

    fn value(&mut self, value: &impl Serialize) {
        self.out.push_str(&match self.layout {
            Layout::Canonical => canonical(value),
            Layout::Indented => spaced(value),
        });
    }

    pub fn member(&mut self, name: &str, value: &impl Serialize) {
        self.name(name);
        self.value(value);
    }

    /// A member that is left out if there is nothing to say.
    pub fn some(&mut self, name: &str, value: &Option<impl Serialize>) {
        if let Some(value) = value {
            self.member(name, value);
        }
    }

    /// A member that is an object with its own members on the lines that follow.
    pub fn object(&mut self, name: &str, members: impl FnOnce(&mut Lines)) {
        self.name(name);
        self.within('{', '}', members);
    }

    /// The same for a map: each entry is a member.
    pub fn map<K: fmt::Display, V: Serialize>(&mut self, name: &str, map: &BTreeMap<K, V>) {
        self.object(name, |entries| {
            for (key, value) in map {
                entries.member(&key.to_string(), value);
            }
        });
    }

    /// A member that is a list with its items on the lines that follow.
    pub fn list(&mut self, name: &str, items: impl FnOnce(&mut Lines)) {
        self.name(name);
        self.within('[', ']', items);
    }
}

/// The bytes of a file of this kind: what every file starts with, and then its members.
pub(crate) fn file(kind: &str, layout: Layout, members: impl FnOnce(&mut Lines)) -> Vec<u8> {
    let mut out = String::new();
    let mut whole = Lines {
        out: &mut out,
        layout,
        depth: 0,
        any: false,
    };
    whole.within('{', '}', |file| {
        file.member("format", &format!("annotation-station/{kind}"));
        file.member("version", &FORMAT_VERSION.to_string());
        members(file);
    });
    out.push('\n');
    out.into_bytes()
}

/// For `skip_serializing_if`.
pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// For `#[serde(default, deserialize_with = "Strict::read")]` on a member that can be absent: unlike
/// what is derived, `null` is an error, and so is a key that is there twice.
pub(crate) trait Strict<'de>: Sized {
    fn read<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error>;
}

impl<'de, T: Deserialize<'de>> Strict<'de> for Option<T> {
    fn read<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::deserialize(d).map(Some)
    }
}

impl<'de, K: Deserialize<'de> + Ord + fmt::Display, V: Deserialize<'de>> Strict<'de>
    for BTreeMap<K, V>
{
    fn read<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        unique_map(d)
    }
}

/// Deserializes a JSON object into a map, rejecting repeated keys (which `serde_json`
/// would otherwise resolve silently by keeping the last).
pub(crate) fn unique_map<'de, D, K, V>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord + fmt::Display,
    V: Deserialize<'de>,
{
    struct UniqueMap<K, V>(PhantomData<(K, V)>);

    impl<'de, K, V> Visitor<'de> for UniqueMap<K, V>
    where
        K: Deserialize<'de> + Ord + fmt::Display,
        V: Deserialize<'de>,
    {
        type Value = BTreeMap<K, V>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<K, V>()? {
                if out.contains_key(&key) {
                    return Err(A::Error::custom(format!(
                        "the key {:?} appears twice",
                        key.to_string()
                    )));
                }
                out.insert(key, value);
            }
            Ok(out)
        }
    }

    deserializer.deserialize_map(UniqueMap(PhantomData))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `serde_json` does as long as no dependency turns on its feature `preserve_order`.
    #[test]
    fn members_are_in_byte_order_in_canonical_form() {
        let value = serde_json::json!({"b": 1, "a": {"é": "\n", "Z": [true, null]}, "B": 1.5});
        let bytes = r#"{"B":1.5,"a":{"Z":[true,null],"é":"\n"},"b":1}"#;
        assert_eq!(canonical(&value), bytes);
    }

    #[test]
    fn repeated_keys_are_rejected() {
        #[derive(Deserialize)]
        struct S {
            #[serde(deserialize_with = "unique_map")]
            m: BTreeMap<String, u8>,
        }
        let ok = serde_json::from_str::<S>(r#"{"m":{"a":1,"b":2}}"#).unwrap();
        assert_eq!(ok.m.len(), 2);
        let err = serde_json::from_str::<S>(r#"{"m":{"a":1,"a":2}}"#)
            .err()
            .unwrap();
        assert!(err.to_string().contains("appears twice"));
    }
}
