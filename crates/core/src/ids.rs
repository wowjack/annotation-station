//! Identifiers (FORMATS §1.3).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// Lowercase Crockford base32.
const CROCKFORD: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const SUFFIX_LEN: usize = 10;

/// Ten Crockford base32 characters from the first 50 bits of `entropy`.
fn suffix(entropy: &[u8; 16]) -> String {
    let [a, b, c, d, e, f, g, h, ..] = *entropy;
    let bits = u64::from_be_bytes([a, b, c, d, e, f, g, h]);
    (0..SUFFIX_LEN)
        .map(|i| {
            let index = (bits >> (59 - 5 * i)) & 0x1f;
            // `index` < 32 by the mask, so the fallback is never used.
            char::from(CROCKFORD.get(index as usize).copied().unwrap_or(b'0'))
        })
        .collect()
}

fn is_suffix(s: &str) -> bool {
    s.len() == SUFFIX_LEN && s.bytes().all(|b| CROCKFORD.contains(&b))
}

macro_rules! prefixed_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal, $what:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub const PREFIX: &'static str = $prefix;

            /// A fresh id from caller-supplied entropy.
            pub fn generate(entropy: &[u8; 16]) -> Self {
                Self(format!("{}{}", $prefix, suffix(entropy)))
            }

            pub fn parse(s: &str) -> Result<Self> {
                match s.strip_prefix($prefix) {
                    Some(rest) if is_suffix(rest) => Ok(Self(s.to_owned())),
                    _ => Err(CoreError::invalid_file(format!(
                        "{:?} is not a valid {} id ({} followed by 10 base32 characters)",
                        s, $what, $prefix
                    ))),
                }
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = CoreError;
            fn try_from(s: String) -> Result<Self> {
                Self::parse(&s)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> String {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

prefixed_id!(
    /// A project: `p_` + 10 characters.
    ProjectId,
    "p_",
    "project"
);
prefixed_id!(
    /// A codebook group: `g_` + 10 characters.
    GroupId,
    "g_",
    "group"
);
prefixed_id!(
    /// A code: `c_` + 10 characters.
    CodeId,
    "c_",
    "code"
);
prefixed_id!(
    /// A view: `v_` + 10 characters.
    ViewId,
    "v_",
    "view"
);

/// A unit: an opaque string of 1–500 bytes without control characters, chosen by the
/// importer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UnitId(String);

impl UnitId {
    pub const MAX_BYTES: usize = 500;

    pub fn parse(s: &str) -> Result<Self> {
        if s.is_empty() || s.len() > Self::MAX_BYTES {
            return Err(CoreError::invalid_file(format!(
                "a unit id must be 1–{} bytes long; {:?} is {} bytes",
                Self::MAX_BYTES,
                truncate(s),
                s.len()
            )));
        }
        if s.chars().any(char::is_control) {
            return Err(CoreError::invalid_file(format!(
                "a unit id must not contain control characters (line breaks, tabs, …): {:?}",
                truncate(s)
            )));
        }
        Ok(Self(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for UnitId {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self> {
        Self::parse(&s)
    }
}

impl From<UnitId> for String {
    fn from(id: UnitId) -> String {
        id.0
    }
}

impl fmt::Display for UnitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// At most 60 characters of `s`, for messages.
pub(crate) fn truncate(s: &str) -> String {
    const MAX: usize = 60;
    if s.chars().count() <= MAX {
        s.to_owned()
    } else {
        let mut t: String = s.chars().take(MAX).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_have_the_documented_form() {
        let id = ProjectId::generate(&[0xff; 16]);
        assert_eq!(id.as_str(), "p_zzzzzzzzzz");
        let id = CodeId::generate(&[0; 16]);
        assert_eq!(id.as_str(), "c_0000000000");
        // 0x08 0x86 0x42 … = 00001 00010 00011 00100 …: the first 50 bits, 5 per char.
        let entropy = [
            0x08, 0x86, 0x42, 0x98, 0xe8, 0x4a, 0x96, 0xc6, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(GroupId::generate(&entropy).as_str(), "g_123456789a");
    }

    #[test]
    fn generated_ids_parse() {
        for byte in 0..=255u8 {
            let entropy = [byte; 16];
            let id = ViewId::generate(&entropy).to_string();
            assert_eq!(ViewId::parse(&id).unwrap().as_str(), id);
        }
    }

    #[test]
    fn malformed_ids_are_rejected() {
        for bad in [
            "",
            "p_",
            "p_123456789",
            "p_123456789ab",
            "p_123456789U", // not lowercase Crockford
            "p_12345678il", // i, l are not in the alphabet
            "g_1234567890", // wrong prefix
            "P_1234567890",
        ] {
            assert!(ProjectId::parse(bad).is_err(), "{bad:?}");
        }
        assert!(ProjectId::parse("p_0123456789").is_ok());
    }

    #[test]
    fn ids_round_trip_through_json() {
        let id: CodeId = serde_json::from_str("\"c_5k2m9x1qab\"").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"c_5k2m9x1qab\"");
        assert!(serde_json::from_str::<CodeId>("\"g_5k2m9x1qab\"").is_err());
    }

    #[test]
    fn unit_ids_follow_the_rules() {
        assert!(UnitId::parse("R_1a2b|Q1").is_ok());
        assert!(UnitId::parse("ü").is_ok());
        assert!(UnitId::parse(&"x".repeat(500)).is_ok());
        assert!(UnitId::parse(&"x".repeat(501)).is_err());
        assert!(UnitId::parse(&"é".repeat(251)).is_err()); // 502 bytes
        assert!(UnitId::parse("").is_err());
        assert!(UnitId::parse("a\nb").is_err());
        assert!(UnitId::parse("a\tb").is_err());
        assert!(UnitId::parse("a\u{7f}").is_err());
    }
}
