//! What a coder's file is made of (FORMATS §4.2, §4.3 and §4.6): registers, alone, in objects and in
//! maps. All of them are read, joined and gone through in the same way.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display};

use serde::de::{Deserializer, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::json::{Strict, canonical, is_default, unique_map};
use crate::ids::{BatchId, CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId};
use crate::merge::UNNAMED;
use crate::model::{Color, Reg, Stamp};

/// One register of a coder, or many together.
pub(crate) trait Registers: Clone {
    /// Takes over every register of another version of the same file that counts over the one here
    /// (FORMATS §5.2).
    fn join(&mut self, other: &Self);

    /// Calls `see` with every stamp and its place, which is somewhere in `place`.
    fn stamps(&self, place: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp));
}

impl<T: Clone + Serialize> Registers for Reg<T> {
    fn join(&mut self, other: &Self) {
        if !self.counts_over(other) {
            self.clone_from(other);
        }
    }

    fn stamps(&self, place: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp)) {
        see(place, self.stamp());
    }
}

impl<R: Registers> Registers for Option<R> {
    fn join(&mut self, other: &Self) {
        match (self.as_mut(), other) {
            (Some(own), Some(other)) => own.join(other),
            (None, other) => self.clone_from(other),
            (Some(_), None) => {}
        }
    }

    fn stamps(&self, place: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp)) {
        self.iter().for_each(|own| own.stamps(place, see));
    }
}

impl<K: Clone + Ord + Display, R: Registers> Registers for BTreeMap<K, R> {
    fn join(&mut self, other: &Self) {
        for (key, other) in other {
            match self.entry(key.clone()) {
                Entry::Occupied(mut own) => own.get_mut().join(other),
                Entry::Vacant(place) => {
                    place.insert(other.clone());
                }
            }
        }
    }

    fn stamps(&self, place: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp)) {
        for (key, own) in self {
            own.stamps(&format_args!("{place} {key}"), see);
        }
    }
}

/// Defines objects of registers. A member that is absent has none, and other members are an error.
macro_rules! registers {
    ($($(#[$about:meta])* $name:ident {
        $($(#[$doc:meta])* $member:ident: $type:ty,)*
    })*) => {$(
        $(#[$about])*
        #[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name {$(
            $(#[$doc])*
            #[serde(deserialize_with = "Strict::read", skip_serializing_if = "is_default")]
            pub $member: $type,
        )*}

        impl Registers for $name {
            fn join(&mut self, other: &Self) {
                $(self.$member.join(&other.$member);)*
            }

            fn stamps(&self, place: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp)) {
                $(self.$member.stamps(&format_args!("{place} {}", stringify!($member)), see);)*
            }
        }
    )*};
}

registers! {
    /// A coder's personal registers for one unit.
    UnitRegs {
        /// They looked at their coding again and found it right, unless that is taken back.
        checked: Option<Reg<bool>>,
        /// The codebook `codes` was written with; the original one if absent.
        codebook: Option<Reg<CodebookId>>,
        /// When they had last looked at the unit, if they only carried `codes` over to another
        /// codebook with the same stamp.
        coded: Option<Reg<u64>>,
        codes: Option<Reg<Coding>>,
        comments: BTreeMap<CommentId, Reg<Comment>>,
        flag: Option<Reg<bool>>,
        /// As which batch has it they learned that the unit is.
        noticed: Option<Reg<BatchId>>,
    }

    /// What of one coder's work is left out (FORMATS §5.12): up to which stamp, or 0 for nothing.
    LeftOutRegs {
        /// Everything they did.
        all: Option<Reg<u64>>,
        /// Their codes and flag on a unit.
        units: BTreeMap<UnitId, Reg<u64>>,
        comments: BTreeMap<CommentId, Reg<u64>>,
    }

    /// The shared registers of one codebook this coder wrote (FORMATS §4.6).
    CodebookRegs {
        name: Option<Reg<String>>,
        /// The codebooks it was made from: none (empty), one (a copy) or two (a merge). Written
        /// once, when it is made; its stamp is when that was.
        from: Option<Reg<Vec<CodebookId>>>,
        /// Never on the original codebook.
        deleted: Option<Reg<bool>>,
        locked: Option<Reg<bool>>,
        /// Order of the top-level nodes.
        root_children: Option<Reg<Vec<NodeId>>>,
        nodes: BTreeMap<NodeId, NodeRegs>,
        /// What the team agreed on for a unit; `None` means cleared.
        consensus: BTreeMap<UnitId, Reg<Coding>>,
    }
}

impl CodebookRegs {
    /// Whether nothing is said about the codebook.
    pub fn is_empty(&self) -> bool {
        let Self {
            name,
            from,
            deleted,
            locked,
            root_children,
            nodes,
            consensus,
        } = self;
        name.is_none()
            && from.is_none()
            && deleted.is_none()
            && locked.is_none()
            && root_children.is_none()
            && nodes.values().all(|regs| regs.0.is_empty())
            && consensus.is_empty()
    }
}

impl UnitRegs {
    /// The stamps of the codes and of the flag, as far as they say anything.
    pub fn sayings(&self) -> impl Iterator<Item = u64> {
        let codes = self.codes.as_ref().filter(|c| c.v.is_some()).map(|c| c.t);
        let flag = self.flag.as_ref().filter(|d| d.v).map(|d| d.t);
        codes.into_iter().chain(flag)
    }

    /// The stamp of whichever of them is later.
    pub fn said(&self) -> Option<u64> {
        self.sayings().max()
    }
}

/// The registers of one codebook node this coder wrote (FORMATS §4.3).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct NodeRegs(pub BTreeMap<Part, Reg<Said>>);

/// What can be said about a node, by the name of the register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Part {
    /// The order of what is in a group. Codes have none.
    #[cfg_attr(feature = "typegen", ts(skip))]
    Children,
    Color,
    /// Whether it is there at all.
    Deleted,
    Description,
    /// Who made it. Written once; its stamp is when that was.
    #[cfg_attr(feature = "typegen", ts(skip))]
    Made,
    /// The node of the same kind that it is merged into.
    MergedInto,
    Name,
    /// Where it is.
    Parent,
}

impl Part {
    pub const ALL: [Self; 8] = [
        Self::Children,
        Self::Color,
        Self::Deleted,
        Self::Description,
        Self::Made,
        Self::MergedInto,
        Self::Name,
        Self::Parent,
    ];
}

impl Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(canonical(self).trim_matches('"'))
    }
}

/// What a register says about a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Said {
    Children(Vec<NodeId>),
    Color(Option<Color>),
    Deleted(bool),
    Description(String),
    Made(CoderId),
    MergedInto(Option<NodeId>),
    Name(String),
    Parent(Option<GroupId>),
}

impl Said {
    pub fn part(&self) -> Part {
        match self {
            Self::Children(_) => Part::Children,
            Self::Color(_) => Part::Color,
            Self::Deleted(_) => Part::Deleted,
            Self::Description(_) => Part::Description,
            Self::Made(_) => Part::Made,
            Self::MergedInto(_) => Part::MergedInto,
            Self::Name(_) => Part::Name,
            Self::Parent(_) => Part::Parent,
        }
    }

    /// What a node is as long as nobody says anything else.
    pub fn unsaid(part: Part) -> Option<Self> {
        Some(match part {
            Part::Children => Self::Children(Vec::new()),
            Part::Color => Self::Color(None),
            Part::Deleted => Self::Deleted(false),
            Part::Description => Self::Description(String::new()),
            Part::Made => return None,
            Part::MergedInto => Self::MergedInto(None),
            Part::Name => Self::Name(UNNAMED.to_owned()),
            Part::Parent => Self::Parent(None),
        })
    }

    fn read(part: Part, value: Value) -> serde_json::Result<Self> {
        use serde_json::from_value as read;
        match part {
            Part::Children => read(value).map(Self::Children),
            Part::Color => read(value).map(Self::Color),
            Part::Deleted => read(value).map(Self::Deleted),
            Part::Description => read(value).map(Self::Description),
            Part::Made => read(value).map(Self::Made),
            Part::MergedInto => read(value).map(Self::MergedInto),
            Part::Name => read(value).map(Self::Name),
            Part::Parent => read(value).map(Self::Parent),
        }
    }
}

impl NodeRegs {
    pub fn put(&mut self, reg: Reg<Said>) {
        self.0.insert(reg.v.part(), reg);
    }
}

impl FromIterator<Reg<Said>> for NodeRegs {
    fn from_iter<I: IntoIterator<Item = Reg<Said>>>(regs: I) -> Self {
        Self(regs.into_iter().map(|reg| (reg.v.part(), reg)).collect())
    }
}

impl<'de> Deserialize<'de> for NodeRegs {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let regs = unique_map::<D, Part, Reg<Value>>(d)?.into_iter();
        let read = |(part, Reg { c, t, v })| Said::read(part, v).map(|v| Reg { c, t, v });
        regs.map(read)
            .collect::<Result<_, _>>()
            .map_err(D::Error::custom)
    }
}

impl Registers for NodeRegs {
    fn join(&mut self, other: &Self) {
        self.0.join(&other.0);
    }

    fn stamps(&self, place: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp)) {
        self.0.stamps(place, see);
    }
}

/// A set of codes, sorted. A code listed twice in a file is an error, not merged.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", as = "Vec<CodeId>")
)]
pub struct CodeSet(pub BTreeSet<CodeId>);

impl<'de> Deserialize<'de> for CodeSet {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let list = Vec::<CodeId>::deserialize(d)?;
        let len = list.len();
        let set: BTreeSet<CodeId> = list.into_iter().collect();
        if set.len() != len {
            return Err(Error::custom("a code appears twice in a set"));
        }
        Ok(Self(set))
    }
}

/// What a coder or the team says about a unit: its codes, none of them if nothing applies, or
/// `None` if they do not say anything (any more).
pub type Coding = Option<CodeSet>;

/// One comment, by the coder whose file holds it (FORMATS §4.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    /// What it says; `""` once deleted.
    pub text: String,
    /// The comment whose thread it answers; never a reply itself.
    #[serde(default, deserialize_with = "Strict::read", skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<CommentId>,
    /// The stamp of its first version, which edits keep.
    pub posted: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

/// What a comment is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum CommentedOn {
    Unit { unit: UnitId },
    Node { node: NodeId },
}

/// How a unit counts (FORMATS §5.11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RowVersion {
    /// The batch whose version it is.
    pub batch: BatchId,
    /// `false` leaves it out.
    pub counts: bool,
}
