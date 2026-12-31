//! Decisions about what another copy has that is new: what they can be about, and which one
//! counts.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::format::coder::CommentedOn;
use crate::format::coder::Part;
use crate::ids::{BatchId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId};
use crate::merge::Decision;
use crate::model::{MAX_NODE_NAME, MAX_TEXT, Stamp, check_text};

/// What a change is about. There is at most one about each.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "about", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum About {
    /// One part of what the columns are for.
    Setup {
        part: SetupPart,
    },
    /// Whether units are coded independently.
    Independent {},
    /// The codebook I code with, chosen in another copy of mine.
    Uses {},
    /// A coder: new, left out altogether or brought back, or with more work though I left them
    /// out.
    Coder {
        coder: CoderId,
    },
    /// What a coder is called. There is nothing to decide about it.
    CoderName {
        coder: CoderId,
    },
    /// Units that were added together: new, left out or brought back.
    Batch {
        batch: BatchId,
    },
    /// A unit with other values, left out or brought back.
    Unit {
        unit: UnitId,
    },
    NewCodebook {
        codebook: CodebookId,
    },
    Codebook {
        codebook: CodebookId,
        part: BookPart,
    },
    NewNode {
        codebook: CodebookId,
        node: NodeId,
    },
    /// Part of a code or group. If it is `deleted`, what was deleted or restored with it, too.
    Node {
        codebook: CodebookId,
        node: NodeId,
        part: Part,
    },
    /// The order of what is in a group, or at the top level.
    Order {
        codebook: CodebookId,
        #[cfg_attr(feature = "typegen", ts(optional))]
        group: Option<GroupId>,
    },
    /// The codes and the flag of a coder on a unit.
    Coding {
        coder: CoderId,
        unit: UnitId,
    },
    Consensus {
        codebook: CodebookId,
        unit: UnitId,
    },
    Comment {
        coder: CoderId,
        comment: CommentId,
    },
}

/// The parts of a setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum SetupPart {
    GroupBy,
    Order,
    Show,
    Codes,
    Layout,
    PageSize,
    Filters,
}

/// What of a codebook as a whole can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum BookPart {
    Name,
    Locked,
    Deleted,
}

/// Changes that belong together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Section {
    Project,
    Coders,
    Units,
    Codebooks,
    Codings,
    Consensus,
    Comments,
}

impl About {
    pub fn section(&self) -> Section {
        match self {
            Self::Setup { .. } | Self::Independent {} | Self::Uses {} => Section::Project,
            Self::Coder { .. } | Self::CoderName { .. } => Section::Coders,
            Self::Batch { .. } | Self::Unit { .. } => Section::Units,
            Self::NewCodebook { .. }
            | Self::Codebook { .. }
            | Self::NewNode { .. }
            | Self::Node { .. }
            | Self::Order { .. } => Section::Codebooks,
            Self::Coding { .. } => Section::Codings,
            Self::Consensus { .. } => Section::Consensus,
            Self::Comment { .. } => Section::Comments,
        }
    }

    /// Whether a text can be written instead of either side's.
    fn takes(&self, text: &str) -> bool {
        let (longest, shortest, lines) = match self {
            Self::Codebook {
                part: BookPart::Name,
                ..
            }
            | Self::Node {
                part: Part::Name, ..
            } => (MAX_NODE_NAME, 1, false),
            Self::Node {
                part: Part::Description,
                ..
            } => (MAX_TEXT, 0, true),
            _ => return false,
        };
        check_text("It", text, shortest, longest, lines).is_ok()
    }
}

/// What to do with a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", rename = "IncomingChoice")
)]
pub enum Choice {
    /// As the other copy has it. A new code or group that is proposed to be the same as one of
    /// mine is that, described as in the other copy.
    Take {},
    /// As it was here.
    Leave {},
    /// A name or description of my own.
    Write { text: String },
    /// A new code or group is the same as one of mine, with this description if theirs differ.
    SameAs {
        node: NodeId,
        #[cfg_attr(feature = "typegen", ts(optional))]
        description: Option<String>,
    },
    /// A new code or group is one of its own, whatever mine are called.
    Separate {},
}

/// Which changes a decision is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "which", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Which {
    One {
        change: About,
    },
    /// All of them, or those of a section, or those one coder made. Changes that have to be
    /// decided are not among them, or, if it is about what is `asked`, nothing else is.
    All {
        section: Option<Section>,
        by: Option<CoderId>,
        asked: bool,
    },
}

/// One decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Act {
    pub which: Which,
    /// `None` takes earlier decisions back.
    pub choice: Option<Choice>,
    /// The latest stamp in my copy when I decided. What I change later is decided anew.
    pub at: u64,
}

/// Something to say about a unit, code or group when merging: it becomes a comment of mine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Note {
    pub on: CommentedOn,
    pub text: String,
}

/// All that was decided so far, to be kept until the merge is finished.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Decisions {
    /// Where two are about one change, the later one counts.
    pub acts: Vec<Act>,
    /// At most one about each thing.
    pub notes: Vec<Note>,
}

impl Choice {
    /// Whether it can be made about something, whatever there is by now.
    fn suits(&self, about: &About) -> bool {
        match self {
            Self::Take {} | Self::Leave {} => true,
            Self::Write { text } => about.takes(text),
            Self::Separate {} => matches!(about, About::NewNode { .. }),
            Self::SameAs { node, description } => {
                let text = description.as_deref().unwrap_or_default();
                let new =
                    matches!(about, About::NewNode { node: new, .. } if new.kind() == node.kind());
                new && check_text("It", text, 0, MAX_TEXT, true).is_ok()
            }
        }
    }
}

impl Decisions {
    /// Nothing is decided by a choice that cannot be made.
    pub fn add(&mut self, act: Act) {
        if let (Which::One { change }, Some(choice)) = (&act.which, &act.choice)
            && !choice.suits(change)
        {
            return;
        }
        self.acts.retain(|a| a.which != act.which);
        self.acts.push(act);
    }

    /// An empty text takes the note away.
    pub fn put_note(&mut self, note: Note) {
        self.notes.retain(|n| n.on != note.on);
        if !note.text.trim().is_empty() {
            self.notes.push(note);
        }
    }
}

/// The decisions, ready to be looked up.
pub(super) struct Choices<'a> {
    one: BTreeMap<&'a About, (usize, &'a Act)>,
    /// Those about several changes, the last one first.
    many: Vec<(usize, &'a Act)>,
    /// The stamp of what is written for them.
    pub at: Stamp,
}

impl<'a> Choices<'a> {
    pub fn of(decisions: &'a Decisions, at: Stamp) -> Self {
        let mut out = Self {
            one: BTreeMap::new(),
            many: Vec::new(),
            at,
        };
        for (place, act) in decisions.acts.iter().enumerate() {
            match &act.which {
                Which::One { change } => drop(out.one.insert(change, (place, act))),
                Which::All { .. } => out.many.push((place, act)),
            }
        }
        out.many.reverse();
        out
    }

    /// What was decided about a change, the last decision first, but nothing from before one that
    /// takes earlier ones back, or from before my copy last changed the same thing.
    fn find(&self, new: &New) -> impl Iterator<Item = &'a Act> + use<'a> {
        let by = new.by.as_ref().map(|d| &d.by);
        let covers = |which: &Which| match which {
            Which::One { .. } => false,
            Which::All {
                section,
                by: whose,
                asked,
            } => {
                section.is_none_or(|s| s == new.about.section())
                    && whose.as_ref().is_none_or(|w| Some(w) == by)
                    && *asked == new.asks()
            }
        };
        let one = self.one.get(&new.about);
        let many = self.many.iter().filter(|(_, act)| covers(&act.which));
        let mut acts: Vec<(usize, &'a Act)> = one.into_iter().chain(many).copied().collect();
        acts.sort_by_key(|(place, _)| Reverse(*place));
        let since = new.since;
        let acts = acts.into_iter().map(|(_, act)| act);
        acts.take_while(move |act| act.choice.is_some() && act.at >= since)
    }

    /// Which decision about one change was made when, to tell which one was the last.
    pub fn place(&self, about: &About) -> Option<usize> {
        self.one.get(about).map(|(place, _)| *place)
    }

    /// What becomes of a change. `same` says when a node that it can be the same as was last
    /// changed; `None` if it cannot be the same as that.
    pub fn settle(&self, new: New, same: impl Fn(&NodeId) -> Option<u64>) -> Change {
        let acts = (new.preset != Preset::Shown).then(|| self.find(&new));
        let chosen = acts.into_iter().flatten().find_map(|act| {
            let choice = act.choice.as_ref().filter(|c| c.suits(&new.about))?;
            Some(match choice {
                Choice::Take {} => match &new.preset {
                    Preset::Same(node) => Fate::Same {
                        node: node.clone(),
                        description: None,
                    },
                    Preset::Describe(node, theirs) => Fate::Same {
                        node: node.clone(),
                        description: Some(theirs.clone()),
                    },
                    _ => Fate::Take {},
                },
                Choice::Leave {} => Fate::Leave {},
                Choice::Separate {} => Fate::Take {},
                Choice::Write { text } => Fate::Write { text: text.clone() },
                Choice::SameAs { node, description } => {
                    same(node).filter(|changed| *changed <= act.at)?;
                    Fate::Same {
                        node: node.clone(),
                        description: description.clone(),
                    }
                }
            })
        });
        Change {
            ask: new.asks(),
            decided: chosen.is_some(),
            fate: chosen.unwrap_or(match new.preset {
                Preset::Shown => Fate::Shown {},
                _ if new.out => Fate::Leave {},
                Preset::Take => Fate::Take {},
                Preset::Same(node) => Fate::Same {
                    node,
                    description: None,
                },
                Preset::Describe(..) | Preset::Ask => Fate::Open {},
            }),
            change: new.about,
            by: new.by,
            ruled: new.ruled,
            why: new.why,
            moot: false,
        }
    }
}

/// A change that is new, before it is decided.
pub(super) struct New {
    pub about: About,
    /// Who made it, and when.
    pub by: Option<Decision>,
    pub ruled: bool,
    /// When my copy last changed the same thing, or whatever `why` names. What was decided before
    /// that was about something else.
    pub since: u64,
    pub preset: Preset,
    /// It is proposed to be left out.
    pub out: bool,
    pub why: Option<Why>,
}

impl New {
    /// A change that is taken in unless something else is decided.
    pub fn of(about: About, by: Option<Decision>, since: u64) -> Self {
        Self {
            about,
            by,
            ruled: false,
            since,
            preset: Preset::Take,
            out: false,
            why: None,
        }
    }

    /// Whether it has to be decided.
    fn asks(&self) -> bool {
        matches!(self.preset, Preset::Describe(..) | Preset::Ask) && !self.out
    }

    /// My copy also changed something else that this is about.
    #[must_use]
    pub fn and_since(self, t: u64) -> Self {
        Self {
            since: self.since.max(t),
            ..self
        }
    }

    /// It has to be decided if there is a reason to.
    #[must_use]
    pub fn asking(self, why: Option<Why>) -> Self {
        let preset = if why.is_some() {
            Preset::Ask
        } else {
            self.preset
        };
        Self {
            preset,
            why,
            ..self
        }
    }
}

/// What becomes of a change unless something else is decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Preset {
    /// There is nothing to decide.
    Shown,
    Take,
    /// It is the same as this node of mine.
    Same(NodeId),
    /// It is, but it has to be decided how it is described: this is how the other copy does.
    Describe(NodeId, String),
    /// It has to be decided.
    Ask,
}

/// What becomes of a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "fate", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Fate {
    /// It comes in, and there is nothing to decide about it.
    Shown {},
    Take {},
    Leave {},
    Write {
        text: String,
    },
    Same {
        node: NodeId,
        /// If it is not described as the node is.
        description: Option<String>,
    },
    /// Not decided yet. Until then it is left out.
    Open {},
}

impl Fate {
    pub(super) fn taken(&self) -> bool {
        matches!(self, Self::Take {} | Self::Shown {})
    }

    /// Whether nothing comes in: it is left out, or not decided yet.
    pub(super) fn keeps_out(&self) -> bool {
        matches!(self, Self::Leave {} | Self::Open {})
    }
}

/// What stands against a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Why {
    /// Both copies changed it.
    BothChanged {},
    /// Whoever deleted or locked it did not know that the other changed or used it.
    ChangedSince {
        /// Codes and groups that were changed, or that something was put into.
        nodes: Vec<NodeId>,
        /// How many codings and consensuses used it.
        uses: usize,
    },
    /// I have some with the same name.
    SameName { nodes: Vec<NodeId> },
    /// It is the same as this one of mine, but described differently.
    OtherDescription { node: NodeId },
    /// Moves or merges of these nodes in my copy cannot hold together with it.
    CannotBothHold { nodes: Vec<NodeId> },
    /// This work is left out in my copy, and was changed since.
    LeftOutBefore {},
}

/// A change that is new in the other copy, and what becomes of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", rename = "IncomingChange")
)]
pub struct Change {
    pub change: About,
    /// Who made it, and when.
    pub by: Option<Decision>,
    /// What is new is that somebody left out a coder's work, or brought it back.
    pub ruled: bool,
    /// It has to be decided.
    pub ask: bool,
    /// I decided it, alone or with others.
    pub decided: bool,
    pub fate: Fate,
    /// Why it has to be decided, or what to consider about it.
    pub why: Option<Why>,
    /// It makes no difference, because of what becomes of another change.
    #[serde(skip)]
    pub(super) moot: bool,
}

impl Change {
    /// Whether nothing can be merged before it is decided.
    pub fn is_open(&self) -> bool {
        self.fate == Fate::Open {} && !self.moot
    }
}
