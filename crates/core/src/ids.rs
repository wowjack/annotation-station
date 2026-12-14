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

/// Entropy for the `n`-th of many ids made from the same entropy: their suffixes count up
/// from the first one's, so they differ for every `n` below 2^50.
pub(crate) fn nth(entropy: &[u8; 16], n: u64) -> [u8; 16] {
    let [a, b, c, d, e, f, g, h, rest @ ..] = *entropy;
    let bits = u64::from_be_bytes([a, b, c, d, e, f, g, h]).wrapping_add(n << 14);
    let [a, b, c, d, e, f, g, h] = bits.to_be_bytes();
    let [i, j, k, l, m, n, o, p] = rest;
    [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p]
}

fn is_suffix(s: &str) -> bool {
    s.len() == SUFFIX_LEN && s.bytes().all(|b| CROCKFORD.contains(&b))
}

macro_rules! prefixed_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal, $what:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        #[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, type = "string"))]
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
    /// A codebook: `b_` + 10 characters.
    CodebookId,
    "b_",
    "codebook"
);

impl Default for CodebookId {
    fn default() -> Self {
        Self::original()
    }
}

impl CodebookId {
    /// The codebook every project starts with (FORMATS §4.6). Generated ids are random, so
    /// none is ever this one.
    pub fn original() -> Self {
        Self("b_0000000000".to_owned())
    }
}

/// A codebook node: a code or a group. The kind is the id's prefix, so it can never
/// change and two coders can never disagree about it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, type = "string"))]
pub enum NodeId {
    Code(CodeId),
    Group(GroupId),
}

impl NodeId {
    pub fn parse(s: &str) -> Result<Self> {
        if s.starts_with(GroupId::PREFIX) {
            GroupId::parse(s).map(Self::Group)
        } else {
            CodeId::parse(s).map(Self::Code)
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Code(c) => c.as_str(),
            Self::Group(g) => g.as_str(),
        }
    }

    pub fn as_group(&self) -> Option<&GroupId> {
        match self {
            Self::Group(g) => Some(g),
            Self::Code(_) => None,
        }
    }

    pub fn as_code(&self) -> Option<&CodeId> {
        match self {
            Self::Code(c) => Some(c),
            Self::Group(_) => None,
        }
    }
}

/// Byte order of the id, as in files (FORMATS §1.5).
impl Ord for NodeId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl PartialOrd for NodeId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl TryFrom<String> for NodeId {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self> {
        Self::parse(&s)
    }
}

impl From<NodeId> for String {
    fn from(id: NodeId) -> String {
        id.as_str().to_owned()
    }
}

impl From<CodeId> for NodeId {
    fn from(c: CodeId) -> Self {
        Self::Code(c)
    }
}

impl From<GroupId> for NodeId {
    fn from(g: GroupId) -> Self {
        Self::Group(g)
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A coder: a slug of their name, `-`, and four hex digits (`alex-7f3a`). Identity comes
/// from the `coder` member of a file, never from its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, type = "string"))]
pub struct CoderId(String);

impl CoderId {
    pub const MAX_SLUG: usize = 24;
    /// The slug of the consensus coder's id, and their name.
    pub const CONSENSUS_SLUG: &str = "consensus";
    pub const CONSENSUS_NAME: &str = "Consensus";

    pub fn parse(s: &str) -> Result<Self> {
        let valid = s.rsplit_once('-').is_some_and(|(slug, hex)| {
            hex.len() == 4
                && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                && slug.len() <= Self::MAX_SLUG
                && !slug.is_empty()
                && slug.split('-').all(|part| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                })
        });
        if valid {
            Ok(Self(s.to_owned()))
        } else {
            Err(CoreError::invalid_file(format!(
                "{:?} is not a valid coder id (a lowercase slug, \"-\" and four hex digits)",
                truncate(s)
            )))
        }
    }

    /// A new id for a coder called `name`: the first of up to eight candidates (one per two
    /// bytes of entropy) that `taken` rejects not; `None` if all eight are taken.
    pub fn generate(
        name: &str,
        entropy: &[u8; 16],
        taken: impl Fn(&CoderId) -> bool,
    ) -> Option<Self> {
        let slug = slug(name, "coder");
        entropy
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                let hex: String = pair.iter().map(|b| format!("{b:02x}")).collect();
                Self(format!("{slug}-{hex}"))
            })
            .find(|id| !taken(id))
    }

    /// Whether this is the consensus coder (FORMATS §1.3): what they apply is the consensus.
    pub fn is_consensus(&self) -> bool {
        self.0
            .rsplit_once('-')
            .is_some_and(|(slug, _)| slug == Self::CONSENSUS_SLUG)
    }

    /// The id under which a codes column (`codes_column`) is shown: the first one from
    /// `0000` on that is not `taken`. Never the consensus coder's, whatever the label.
    pub(crate) fn for_column(label: &str, taken: impl Fn(&CoderId) -> bool) -> Option<Self> {
        let slug = match slug(label, "codes") {
            s if s == Self::CONSENSUS_SLUG => "codes".to_owned(),
            s => s,
        };
        (0..=u16::MAX)
            .map(|n| Self(format!("{slug}-{n:04x}")))
            .find(|id| !taken(id))
    }

    /// The name of this coder's own file in `coders/`.
    pub fn file_name(&self) -> String {
        format!("{}.json", self.0)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Lowercase ASCII letters and digits of `name`, other runs of characters as one `-`, at
/// most 24 characters; `fallback` if nothing is left.
pub(crate) fn slug(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if out.len() == CoderId::MAX_SLUG {
                break;
            }
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            if out.len() + 1 >= CoderId::MAX_SLUG {
                break;
            }
            out.push('-');
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

impl TryFrom<String> for CoderId {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self> {
        Self::parse(&s)
    }
}

impl From<CoderId> for String {
    fn from(id: CoderId) -> String {
        id.0
    }
}

impl fmt::Display for CoderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A unit: an opaque string of 1–500 bytes without control characters, chosen by the
/// importer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, type = "string"))]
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
    fn ids_made_from_one_entropy_count_up_and_wrap_around() {
        let id = |n| CodeId::generate(&nth(&[0xff; 16], n)).to_string();
        assert_eq!(
            [id(0), id(1), id(33)],
            ["c_zzzzzzzzzz", "c_0000000000", "c_0000000010"]
        );
    }

    #[test]
    fn generated_ids_parse() {
        for byte in 0..=255u8 {
            let entropy = [byte; 16];
            let id = CodeId::generate(&entropy).to_string();
            assert_eq!(CodeId::parse(&id).unwrap().as_str(), id);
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
    fn the_consensus_coder_is_known_by_the_slug_of_their_id() {
        let id = |s: &str| CoderId::parse(s).unwrap();
        assert!(id("consensus-1a2b").is_consensus());
        for other in ["alex-7f3a", "consensus-team-1a2b", "my-consensus-1a2b"] {
            assert!(!id(other).is_consensus(), "{other}");
        }
        let made = CoderId::generate(CoderId::CONSENSUS_NAME, &[7; 16], |_| false).unwrap();
        assert!(made.is_consensus());
        // A codes column called so is still a column, not the consensus coder.
        let column = CoderId::for_column("Consensus", |_| false).unwrap();
        assert_eq!(column.as_str(), "codes-0000");
    }

    #[test]
    fn ids_round_trip_through_json() {
        let id: CodeId = serde_json::from_str("\"c_5k2m9x1qab\"").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"c_5k2m9x1qab\"");
        assert!(serde_json::from_str::<CodeId>("\"g_5k2m9x1qab\"").is_err());
    }

    #[test]
    fn node_ids_take_their_kind_from_the_prefix() {
        assert!(matches!(
            NodeId::parse("c_5k2m9x1qab").unwrap(),
            NodeId::Code(_)
        ));
        assert!(matches!(
            NodeId::parse("g_5k2m9x1qab").unwrap(),
            NodeId::Group(_)
        ));
        assert!(NodeId::parse("v_5k2m9x1qab").is_err());
        let mut ids = [
            NodeId::parse("g_0000000000").unwrap(),
            NodeId::parse("c_zzzzzzzzzz").unwrap(),
        ];
        ids.sort();
        assert_eq!(ids[0].as_str(), "c_zzzzzzzzzz"); // byte order: "c_" before "g_"
    }

    #[test]
    fn coder_ids_follow_the_rules() {
        for ok in [
            "alex-7f3a",
            "a-0000",
            "mary-ann-beef",
            &format!("{}-abcd", "x".repeat(24)),
        ] {
            assert!(CoderId::parse(ok).is_ok(), "{ok}");
        }
        for bad in [
            "alex",
            "alex-7F3A",
            "alex-7f3",
            "-7f3a",
            "al--ex-7f3a",
            "Alex-7f3a",
            "alex_b-7f3a",
            &format!("{}-abcd", "x".repeat(25)),
        ] {
            assert!(CoderId::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn coder_ids_are_generated_from_the_name() {
        let entropy = [0x7f, 0x3a, 0x91, 0xbe, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let none_taken = |_: &CoderId| false;
        assert_eq!(
            CoderId::generate("Alex", &entropy, none_taken)
                .unwrap()
                .as_str(),
            "alex-7f3a"
        );
        assert_eq!(
            CoderId::generate("  Mary Ann O'Brien ", &entropy, none_taken)
                .unwrap()
                .as_str(),
            "mary-ann-o-brien-7f3a"
        );
        assert_eq!(
            CoderId::generate("José", &entropy, none_taken)
                .unwrap()
                .as_str(),
            "jos-7f3a"
        );
        assert_eq!(
            CoderId::generate("李明", &entropy, none_taken)
                .unwrap()
                .as_str(),
            "coder-7f3a"
        );
        let long = CoderId::generate(&"ab ".repeat(30), &entropy, none_taken).unwrap();
        assert!(CoderId::parse(long.as_str()).is_ok(), "{long}");
        let first_taken = |id: &CoderId| id.as_str() == "alex-7f3a";
        assert_eq!(
            CoderId::generate("Alex", &entropy, first_taken)
                .unwrap()
                .as_str(),
            "alex-91be"
        );
        assert!(CoderId::generate("Alex", &entropy, |_| true).is_none());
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
