//! JSON helpers shared by the file formats.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, Visitor};

/// Appends `s` as a JSON string literal, escaped exactly as `serde_json` does.
pub(crate) fn push_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `["a", "b"]`
pub(crate) fn push_string_list(out: &mut String, items: &[String]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        push_string(out, item);
    }
    out.push(']');
}

/// Deserializes a JSON object into a map, rejecting repeated keys (which `serde_json`
/// would otherwise resolve silently by keeping the last).
pub(crate) fn unique_map<'de, D, V>(deserializer: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct UniqueMap<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> Visitor<'de> for UniqueMap<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, V>()? {
                if out.contains_key(&key) {
                    return Err(A::Error::custom(format!("the key {key:?} appears twice")));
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
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn strings_are_escaped_like_serde_json(s in any::<String>()) {
            let mut ours = String::new();
            push_string(&mut ours, &s);
            prop_assert_eq!(ours, serde_json::to_string(&s).unwrap());
        }
    }

    #[test]
    fn control_characters_are_escaped_like_serde_json() {
        let s: String = (0u32..0x80).filter_map(char::from_u32).collect();
        let mut ours = String::new();
        push_string(&mut ours, &s);
        assert_eq!(ours, serde_json::to_string(&s).unwrap());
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
