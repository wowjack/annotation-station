//! Project files: strict parsers and writers (FORMATS §1–§4).

pub mod batch;
pub mod codebook_file;
pub mod coder;
pub mod export;
pub mod json;
pub mod project;
pub(crate) mod registers;
pub mod version;

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::value::{MapAccessDeserializer, StringDeserializer};
use serde::de::{DeserializeOwned, DeserializeSeed, IgnoredAny, MapAccess, Visitor};

use crate::error::{CoreError, ErrorCode, Result};

pub use version::{FORMAT_VERSION, FormatVersion};

/// A file of a project and where it goes: a path relative to the project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Checks `format` and `version` before anything else (FORMATS §1.2).
fn check_header(bytes: &[u8], kind: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Header {
        format: Option<serde_json::Value>,
        version: Option<serde_json::Value>,
    }
    // serde also accepts a struct written as an array; a project file is always an object.
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err(CoreError::invalid_file(
            "not an Annotation Station file (expected a JSON object)",
        ));
    }
    let header: Header = serde_json::from_slice(bytes)
        .map_err(|e| CoreError::invalid_file(format!("not valid JSON: {e}")))?;
    let expected = format!("annotation-station/{kind}");
    match header.format.as_ref().and_then(|f| f.as_str()) {
        Some(f) if f == expected => {}
        other => {
            return Err(CoreError::invalid_file(
                match other.and_then(|f| f.strip_prefix("annotation-station/")) {
                    Some(other) => format!(
                        "this is an Annotation Station file of kind {:?}, not {kind:?}",
                        crate::ids::truncate(other)
                    ),
                    None => "not an Annotation Station file".to_owned(),
                },
            ));
        }
    }
    let version = header.version.as_ref().and_then(|v| v.as_str());
    match version.and_then(FormatVersion::parse) {
        Some(v) if v > FORMAT_VERSION => Err(CoreError::new(
            ErrorCode::NewerVersion,
            format!(
                "saved by Annotation Station {v}, which is newer than this one ({}); reload \
                 the page to get the latest version",
                crate::VERSION
            ),
        )),
        Some(_) => Ok(()),
        None => Err(CoreError::invalid_file(format!(
            "the \"version\" member must be \"major.minor\", such as \"{FORMAT_VERSION}\""
        ))),
    }
}

/// Parses `bytes` as `T`, which has the members of a kind of file but those of the header, after
/// checking that. Errors are `invalid_file` or `newer_version`.
pub(crate) fn parse_versioned<T: DeserializeOwned>(bytes: &[u8], kind: &str) -> Result<T> {
    struct Whole<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Whole<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(WithoutHeader(map)))
        }
    }

    check_header(bytes, kind)?;
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let value = serde::Deserializer::deserialize_map(&mut json, Whole(PhantomData));
    let read = value.and_then(|value| json.end().map(|()| value));
    read.map_err(|e| CoreError::invalid_file(e.to_string()))
}

/// The members of a file without `format` and `version`, which [`check_header`] sees to.
struct WithoutHeader<A>(A);

impl<'de, A: MapAccess<'de>> MapAccess<'de> for WithoutHeader<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        while let Some(name) = self.0.next_key::<String>()? {
            if name != "format" && name != "version" {
                return seed.deserialize(StringDeserializer::new(name)).map(Some);
            }
            self.0.next_value::<IgnoredAny>()?;
        }
        Ok(None)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        self.0.next_value_seed(seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_checked_first() {
        let data = |version: &str| {
            format!(r#"{{"format":"annotation-station/data","version":{version},"x":0}}"#)
        };
        let check = |text: &str| check_header(text.as_bytes(), "data");
        check(&data(&format!("\"{FORMAT_VERSION}\""))).unwrap();

        let kind = |format: &str| format!(r#"{{"format":"{format}","version":"1.0"}}"#);
        let cases = [
            ("{".to_owned(), ErrorCode::InvalidFile, "not valid JSON"),
            (
                r#"["annotation-station/data", "1.0"]"#.to_owned(),
                ErrorCode::InvalidFile,
                "expected a JSON object",
            ),
            (
                r#"{"version":"1.0"}"#.to_owned(),
                ErrorCode::InvalidFile,
                "not an Annotation Station file",
            ),
            (kind("other"), ErrorCode::InvalidFile, "not an Annotation"),
            (
                kind("annotation-station/coder"),
                ErrorCode::InvalidFile,
                "of kind \"coder\"",
            ),
            (
                data("\"99.0\""),
                ErrorCode::NewerVersion,
                "saved by Annotation Station 99.0, which is newer",
            ),
            (data("\"0.9\""), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("\"1\""), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("1.0"), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("1"), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("null"), ErrorCode::InvalidFile, "\"major.minor\""),
        ];
        for (text, code, expected) in cases {
            let err = check(&text).unwrap_err();
            assert_eq!(err.code, code, "{text}");
            assert!(err.message.contains(expected), "{text} → {}", err.message);
        }
    }
}
