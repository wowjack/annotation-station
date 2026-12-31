//! Taking in other copies, deciding by chance.

use std::cell::RefCell;
use std::collections::BTreeSet;

use annotation_station_core::comments::Comments;
use annotation_station_core::format::coder::{CommentedOn, UnitRegs};
use annotation_station_core::ids::{CoderId, NodeId};
use annotation_station_core::incoming::{
    About, Change, Chip, Choice, Decisions, Fate, Incoming, Listing, MergeDetail, MergeFilter,
    MergeItem, Section, Value as Said, Which,
};
use annotation_station_core::merge::{Effective, coding_codebook};
use annotation_station_core::model::CopyNumber;
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::random::pick;
use super::{bundle_at, entropy, registers};

thread_local! {
    static STORY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Notes what happens in a test, to be told when it fails.
pub fn tell(what: impl Into<String>) {
    STORY.with_borrow_mut(|story| story.push(what.into()));
}

/// Begins a new story.
pub fn once_upon_a_time() {
    STORY.with_borrow_mut(Vec::clear);
}

pub fn story() -> String {
    STORY.with_borrow(|story| story.join("\n"))
}

/// The session's project as the file somebody passes on.
pub fn file(s: &Session) -> Vec<u8> {
    let request = serde_json::from_value(bundle_at(1)).unwrap();
    s.export(&request).unwrap().bytes
}

/// Another copy, about which nothing is decided yet.
pub fn incoming(s: &Session, file: &[u8]) -> Incoming {
    Incoming::open(s, file, Decisions::default()).unwrap()
}

/// What became of the project in this copy.
pub fn opened(project: Project, like: &Session, now: u64) -> Session {
    open_as(project, like, Some(like.copy()), now)
}

/// Another copy of the same person's, as on another computer.
pub fn elsewhere(like: &Session, now: u64) -> Session {
    open_as(like.project().clone(), like, None, now)
}

fn open_as(project: Project, like: &Session, copy: Option<CopyNumber>, now: u64) -> Session {
    let mut s = Session::new(project, now);
    let coder = like.identity().unwrap().clone();
    s.set_identity(Identity::Existing { coder, copy }, now, entropy(now))
        .unwrap();
    s
}

/// Finishes a merge and goes on with what comes out.
pub fn finish(s: &mut Session, incoming: &Incoming, now: u64) {
    let me = s.identity().unwrap();
    let kinds: Vec<_> = incoming
        .changes()
        .map(|c| serde_json::to_string(c).unwrap())
        .collect();
    tell(format!("{me} takes in at {now}:\n  {}", kinds.join("\n  ")));
    // Notes get their ids by chance, which are not the same on two computers.
    let chance = entropy(1_000_000 * now + STORY.with_borrow(Vec::len) as u64);
    let merged = incoming.accept(now, chance).unwrap();
    *s = opened(merged.project, s, now);
}

/// Takes in everything as proposed; there must be nothing to decide.
pub fn take_in(s: &mut Session, other: &Session, now: u64) {
    let taken = incoming(s, &file(other));
    assert_nothing(taken.changes().filter(|c| c.is_open()), "open");
    finish(s, &taken, now);
}

pub fn assert_nothing<'a>(changes: impl Iterator<Item = &'a Change>, what: &str) {
    let changes: Vec<_> = changes.map(|c| serde_json::to_string(c).unwrap()).collect();
    let changes = changes.join("\n");
    assert!(changes.is_empty(), "{what}:\n{changes}\nafter\n{}", story());
}

pub fn assert_same(a: &Project, b: &Project, why: &str) {
    let mut different = String::new();
    for id in a.coders.keys().chain(b.coders.keys()) {
        let of = |p: &Project| p.coders.get(id).map(registers).unwrap_or_default();
        let (one, other) = (of(a), of(b));
        for path in one.keys().chain(other.keys()).collect::<BTreeSet<_>>() {
            let (x, y) = (one.get(path), other.get(path));
            if x != y {
                different += &format!("{id}{path}: {x:?}, not {y:?}\n");
            }
        }
    }
    assert!(a == b, "{why}:\n{different}after\n{}", story());
}

/// The same but for what the coders learned of by taking it in.
pub fn assert_alike(a: &Project, b: &Project, why: &str) {
    let without_news = |project: &Project| {
        let mut project = project.clone();
        for doc in project.coders.values_mut() {
            doc.copies.clear();
            doc.noticed.clear();
            doc.units.values_mut().for_each(|regs| regs.noticed = None);
            doc.units.retain(|_, regs| *regs != UnitRegs::default());
        }
        project
    };
    assert_same(&without_news(a), &without_news(b), why);
}

/// As `assert_eq`, with what happened.
pub fn assert_eq_told(is: &Value, should: &Value, why: &str) {
    fn compare(path: &str, a: &Value, b: &Value, out: &mut String) {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for key in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                    let of = |m: &serde_json::Map<_, _>| m.get(key).cloned().unwrap_or_default();
                    compare(&format!("{path}/{key}"), &of(x), &of(y), out);
                }
            }
            (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
                for (place, (a, b)) in x.iter().zip(y).enumerate() {
                    compare(&format!("{path}/{place}"), a, b, out);
                }
            }
            _ if a != b => *out += &format!("{path}: {a}, not {b}\n"),
            _ => {}
        }
    }
    let mut different = String::new();
    compare("", is, should, &mut different);
    assert!(is == should, "{why}:\n{different}after\n{}", story());
}

/// Whatever is new, whether it has to be decided or not.
pub fn everything() -> [Which; 2] {
    [false, true].map(|asked| Which::All {
        section: None,
        by: None,
        asked,
    })
}

/// Leaves out whatever can be.
pub fn leave_everything(incoming: &mut Incoming) {
    incoming.decide(everything(), Some(Choice::Leave {}));
}

/// Leaves out what is still to be decided.
pub fn leave_open(incoming: &mut Incoming) {
    loop {
        let open = incoming.changes().find(|c| c.is_open());
        let Some(change) = open.map(|c| c.change.clone()) else {
            break;
        };
        incoming.decide([Which::One { change }], Some(Choice::Leave {}));
    }
}

/// What is deleted, merged into something else or left out, which shows only when it is looked for.
pub fn put_away(s: &Session) -> Value {
    let mut out = json!({});
    for (coder, doc) in &s.project().coders {
        let left_out = &s.effective().coders[coder].left_out;
        for (unit, regs) in &doc.units {
            let out_there = regs.sayings().map(|t| left_out.on_unit(unit, t).is_some());
            out[coder.as_str()][unit.as_str()] = json!(out_there.collect::<Vec<_>>());
        }
        for (id, comment) in doc.comments() {
            out[coder.as_str()][id.as_str()] = json!(left_out.comment(id, comment.t).is_some());
        }
    }
    for (id, book) in &s.effective().books {
        let eff = s.effective_of(id);
        if book.deleted() {
            out[id.as_str()]["locked"] = json!(book.locked());
        }
        let away = eff.nodes.iter().filter(|(_, n)| !n.live);
        for (node, n) in away {
            out[id.as_str()][node.to_string()] = json!([n.deleted, n.merged_into, n.name]);
        }
    }
    out
}

/// What a person sees of a project, but for the trash and for whose work there is that says
/// nothing.
pub fn seen(s: &Session) -> Value {
    let eff = s.effective();
    let mut out = json!({
        "setup": s.setup().0,
        "independent": eff.independent.as_ref().is_some_and(|w| w.v),
        "uses": s.my_codebook(),
    });
    if let Some(column) = &s.setup().0.codes {
        // The first codebook can be named or not.
        out["setup"]["codes"]["codebook"] = json!(column.codebook());
    }
    let mut nodes = BTreeSet::new();
    for unit in s.dataset().units() {
        out["units"][unit.id.as_str()] = json!(unit.values);
    }
    for (id, book) in &eff.books {
        if book.deleted() || book.unknown {
            continue;
        }
        let eff = s.effective_of(id);
        nodes.extend(eff.nodes.keys().cloned());
        let mut seen = json!({"name": book.name, "locked": book.locked(), "roots": eff.roots});
        for id in eff.displayed() {
            let node = &eff.nodes[&id];
            seen["nodes"][id.to_string()] = json!({
                "name": node.name,
                "description": node.description,
                "color": [&node.color, &node.own_color],
                "children": node.children,
            });
        }
        for (unit, agreed) in &eff.consensus {
            seen["consensus"][unit.as_str()] = json!(agreed.v);
        }
        for (coder, state) in &eff.coders {
            for (unit, codes) in &state.codes {
                out["work"][coder.as_str()][format!("codes on {unit}")] = json!([id, codes]);
            }
        }
        out["books"][id.to_string()] = seen;
    }
    for (coder, state) in &eff.coders {
        for unit in &state.flagged {
            out["work"][coder.as_str()][format!("flag on {unit}")] = json!(true);
        }
        let on_units = state
            .comments
            .iter()
            .map(|(unit, on)| (unit.to_string(), on));
        // Those on codes that are only in a deleted codebook come in with it.
        let on_nodes = (state.code_comments.iter()).filter(|(node, _)| nodes.contains(*node));
        let on_nodes = on_nodes.map(|(node, on)| (node.to_string(), on));
        for (on, comments) in on_units.chain(on_nodes) {
            for (id, comment) in comments.iter().filter(|(_, c)| !c.v.deleted) {
                if state.left_out.comment(id, comment.t).is_none() {
                    let what = format!("comment {id} on {on}");
                    out["work"][coder.as_str()][what] = json!(comment.v.text);
                }
            }
        }
    }
    out
}

/// Checks that whoever is `me` sees nothing new after leaving everything out: only what others
/// have taken back or replaced is gone, and what the other copy had left out can be there.
pub fn assert_nothing_came_in(mut before: Value, mut after: Value, other: &Value, me: &str) {
    let others_work = |seen: &mut Value| {
        let mut work = seen["work"].take();
        let mut mine = work[me].take();
        // What I wrote on another computer comes in, whatever I decide about the rest.
        if let Some(mine) = mine.as_object_mut() {
            mine.retain(|what, _| !what.starts_with("comment"));
        }
        let mine = mine.as_object().filter(|mine| !mine.is_empty());
        (json!(mine), work)
    };
    let (mine, was) = others_work(&mut before);
    let (still_mine, is) = others_work(&mut after);
    assert_eq_told(&still_mine, &mine, "my own work changed");
    for (coder, work) in is.as_object().into_iter().flatten() {
        // What the names in the data stand for is nobody's work. It follows from the codes, also
        // from one that was merged into mine before it came in.
        if coder.starts_with("suggested-") {
            continue;
        }
        for (what, piece) in work.as_object().into_iter().flatten() {
            let left_out_there = other["work"][coder][what].is_null();
            let same = was[coder][what] == *piece;
            assert!(
                same || left_out_there,
                "{what} by {coder} came in after\n{}",
                story()
            );
        }
    }
    // Nobody is asked what else the names in the data stand for. It follows from what a code was
    // called before, unless its name is left out, which it cannot be if both copies have the same.
    let column = before["setup"]["codes"].clone();
    let called = |seen: &Value, code: &Value| {
        let codebook = column["codebook"].as_str().unwrap_or_default();
        let code = code.as_str().unwrap_or_default();
        seen["books"][codebook]["nodes"][code]["name"].clone()
    };
    let names = after.pointer_mut("/setup/codes/names");
    if let Some(names) = names.and_then(Value::as_object_mut) {
        names.retain(|name, code| {
            !column["names"][name].is_null() || called(&before, code) != called(other, code)
        });
    }
    assert_eq_told(&after, &before, "something came in");
}

/// Decisions by chance: about some changes, then about all that are still open.
#[derive(Debug, Clone)]
pub struct Decided {
    some: Vec<(u8, u8, u8)>,
    open: Vec<bool>,
}

pub fn decided() -> impl Strategy<Value = Decided> {
    let i = any::<u8>;
    (
        prop::collection::vec((i(), i(), i()), 0..6),
        prop::collection::vec(any::<bool>(), 1..4),
    )
        .prop_map(|(some, open)| Decided { some, open })
}

/// Decides so that nothing is open in the end. Codes can be made the same as `nodes`.
pub fn decide(incoming: &mut Incoming, nodes: &[NodeId], decided: &Decided) {
    for (which, choice, detail) in &decided.some {
        let changes: Vec<About> = incoming.changes().map(|c| c.change.clone()).collect();
        let Some(change) = pick(&changes, *which) else {
            break;
        };
        let which = match detail % 8 {
            0 => Which::All {
                section: Some(change.section()),
                by: None,
                asked: detail % 3 == 0,
            },
            1 => Which::All {
                section: None,
                by: None,
                asked: detail % 3 == 0,
            },
            _ => Which::One { change },
        };
        let choice = match choice % 6 {
            0 | 1 => Some(Choice::Take {}),
            2 => Some(Choice::Leave {}),
            4 => Some(Choice::Separate {}),
            3 => Some(Choice::Write {
                text: "Mine".to_owned(),
            }),
            _ => pick(nodes, *detail).map(|node| Choice::SameAs {
                node,
                description: (detail % 2 == 0).then(|| "Both".to_owned()),
            }),
        };
        incoming.decide([which], choice);
    }
    for round in 0.. {
        assert!(round < 200, "there is always something left to decide");
        let open = incoming.changes().find(|c| c.is_open());
        let Some(change) = open.map(|c| c.change.clone()) else {
            break;
        };
        let choice = if decided.open[round % decided.open.len()] {
            Choice::Take {}
        } else {
            Choice::Leave {}
        };
        incoming.decide([Which::One { change }], Some(choice));
    }
}

/// Everything that is listed. Each change is in one item, and nothing else is.
pub fn listed(taken: &Incoming) -> Vec<MergeItem> {
    let sections = [
        Section::Project,
        Section::Coders,
        Section::Units,
        Section::Codebooks,
        Section::Codings,
        Section::Consensus,
        Section::Comments,
    ];
    let list = |section: Option<Section>| -> Vec<MergeItem> {
        let filter = MergeFilter {
            show: Listing::Everything,
            section,
            by: None,
        };
        let pages = taken.list(&filter, 0).pages;
        let pages = (0..pages).map(|page| taken.list(&filter, page).items);
        pages.flatten().collect()
    };
    let changes = |items: &[MergeItem]| {
        let changes = items.iter().flat_map(|item| &item.changes);
        let mut changes: Vec<Change> = changes.map(|c| c.change.clone()).collect();
        changes.sort_by(|a, b| a.change.cmp(&b.change));
        changes
    };
    let mut all: Vec<Change> = taken.changes().cloned().collect();
    all.sort_by(|a, b| a.change.cmp(&b.change));
    let items = list(None);
    assert_eq!(changes(&items), all, "after\n{}", story());
    let by_section: Vec<_> = sections.into_iter().flat_map(|s| list(Some(s))).collect();
    assert_eq!(changes(&by_section), all, "after\n{}", story());
    assert_eq!(taken.overview(0).all.changes, all.len());
    by_section
}

/// What is said to come in of somebody's codes or of a comment is what is there afterwards.
fn assert_said(detail: &MergeDetail) {
    for view in &detail.item.changes {
        if !matches!(view.change.fate, Fate::Take {} | Fate::Shown {}) {
            continue;
        }
        let told = || format!("{:?} after\n{}", view.change, story());
        match (&view.change.change, &view.theirs) {
            (About::Coding { coder, .. }, Some(Said::Codes { codes, flag, .. })) => {
                let shown = detail.codings.iter().find(|of| &of.coder == coder);
                let shown = shown.map_or((None, false), |of| (of.codes.clone(), of.flag));
                assert_eq!((codes.clone(), *flag), shown, "{}", told());
            }
            (About::Comment { comment, .. }, Some(Said::Comment { text })) => {
                let shown = detail.comments.iter().find(|c| &c.id == comment);
                let shown = shown.filter(|c| !c.deleted && !c.left_out);
                assert_eq!(text, &shown.map(|c| c.text.clone()), "{}", told());
            }
            _ => {}
        }
    }
}

/// What a merge into the copy `before` shows is what comes out.
pub fn assert_shown(taken: &Incoming, before: &Session, after: &Session) {
    let told = |what: &str| format!("{what} after\n{}", story());
    // Codes and codebooks that nobody defined are there only because they are used, which can
    // change what others are merged into. No file that the app wrote has any. And the codes of a
    // deleted codebook are shown as gone, though codings with it still are what they were.
    let not_shown = |eff: &Effective| {
        let undefined = eff.nodes.values().any(|n| n.placeholder);
        undefined || (eff.book()).is_none_or(|book| book.unknown || book.deleted())
    };
    for item in listed(taken) {
        if let (About::NewNode { codebook, .. }, Some(chip)) = (&item.about, &item.node) {
            let eff = after.effective_of(codebook);
            if not_shown(&eff) {
                continue;
            }
            let node = &eff.nodes[&chip.id];
            assert_eq!(chip.gone, node.deleted, "{}", told(&node.name));
            if node.live {
                assert_eq!(chip.name, node.name, "{}", told("a node"));
                assert_eq!(chip.color, node.color, "{}", told(&node.name));
                let mut place = Vec::new();
                let mut around = node.displayed_parent.clone();
                while let Some(id) = around {
                    let group = &eff.nodes[&NodeId::Group(id)];
                    place.insert(0, group.name.clone());
                    around = group.displayed_parent.clone();
                }
                assert_eq!(item.place, place, "{}", told(&node.name));
            }
        }
        if let About::NewCodebook { codebook } = &item.about {
            let name = &after.effective().books[codebook].name;
            assert_eq!(item.name.as_ref(), Some(name), "{}", told("a codebook"));
        }
        if item.changes.is_empty() {
            continue;
        }
        let detail = taken.detail(&item.about).unwrap();
        assert_eq!(detail.item.changes, item.changes, "{}", told("a detail"));
        assert_said(&detail);
        if let About::NewNode { codebook, node } = &item.about {
            // One can choose any that shows, and the likeliest is said in the list already.
            let mine = before.effective_of(codebook);
            let candidates = detail.candidates.iter().filter(|_| !not_shown(&mine));
            for candidate in candidates {
                let id = &candidate.node.id;
                let shows = mine.nodes[id].live && id.kind() == node.kind();
                assert!(shows, "{}", told(&format!("{id} is no candidate")));
            }
            let alike = detail.candidates.iter().filter(|c| c.alike.is_some());
            let alike: Vec<_> = alike.map(|c| &c.node).collect();
            let like = item.like.as_ref().filter(|chip| !chip.gone);
            assert!(
                like.is_none_or(|chip| alike.contains(&chip)),
                "{}",
                told("like")
            );
        }
        if let (About::Comment { comment, .. }, Some(quote)) = (&item.about, &detail.reply_to) {
            let docs = &after.project().coders;
            let answer = docs
                .values()
                .find_map(|doc| doc.comment(comment))
                .unwrap()
                .1;
            let to = answer.v.reply_to.as_ref().unwrap();
            let answered = docs[&quote.by].comment(to).unwrap().1;
            let state = &after.effective().coders[&quote.by];
            let counts = !answered.v.deleted && state.left_out.comment(to, answered.t).is_none();
            assert!(
                counts,
                "{}",
                told("an answer to a comment that does not count")
            );
            assert_eq!(
                quote.text,
                answered.v.text,
                "{}",
                told("the comment answered")
            );
        }
        if let (Some(on @ CommentedOn::Node { .. }), About::NewNode { codebook, .. }) =
            (&detail.on, &item.about)
        {
            let eff = &after.effective_of(codebook);
            let comments = Comments::on(eff, on).list();
            assert_eq!(detail.comments, comments, "{}", told("comments on a node"));
        }
        let Some(CommentedOn::Unit { unit }) = &detail.on else {
            continue;
        };
        let me = before.identity();
        // Which codebook they look through makes no difference to what they have coded.
        let through_mine = before.effective_of(&before.my_codebook());
        let mine = through_mine.coders.get(me.unwrap());
        let coded = mine.is_some_and(|mine| mine.codes.contains_key(unit));
        let withheld = !coded
            && [before, after]
                .iter()
                .any(|s| s.effective().is_independent());
        assert_eq!(detail.withheld, withheld, "{}", told("what is withheld"));
        let shows = |coder: &CoderId| !withheld || Some(coder) == me;
        let counts = after.dataset().unit(unit);
        let fields = after.dataset().fields().iter().cloned();
        if let Some(unit) = counts {
            let values = fields.zip(unit.values.iter().cloned()).collect();
            assert_eq!(detail.fields, Some(values), "{}", told("a unit"));
        } else {
            continue; // nothing on it counts
        }
        let comments = Comments::on_unit(after.effective(), unit, shows).list();
        assert_eq!(detail.comments, comments, "{}", told("comments on a unit"));
        let codes_of = |chips: &Vec<Chip>, state: &Effective| {
            let there = chips.iter().filter(|chip| !chip.gone);
            let codes = there.filter_map(|chip| chip.id.as_code()).cloned();
            let codes: BTreeSet<_> = codes.collect();
            let codes = Some(codes).filter(|codes| !codes.is_empty() || chips.is_empty());
            codes.filter(|_| state.book().is_some())
        };
        for (coder, doc) in &after.project().coders {
            let regs = doc.units.get(unit).cloned().unwrap_or_default();
            let eff = after.effective_of(&coding_codebook(&regs));
            if not_shown(&eff) {
                continue;
            }
            let of = eff.coders.get(coder);
            let codes = of.and_then(|of| of.codes.get(unit)).cloned();
            let flag = of.is_some_and(|of| of.flagged.contains(unit));
            let shown = detail.codings.iter().find(|of| &of.coder == coder);
            if !shows(coder) {
                assert_eq!(shown, None, "{}", told("something withheld"));
                continue;
            }
            let shown_codes = shown.and_then(|of| codes_of(of.codes.as_ref()?, &eff));
            assert_eq!(
                shown_codes,
                codes,
                "{}",
                told(&format!("{coder} on {unit}"))
            );
            assert_eq!(shown.is_some_and(|of| of.flag), flag, "{}", told("a flag"));
        }
        let my_codebook = before.my_codebook();
        let eff = &after.effective_of(&my_codebook);
        if not_shown(eff) || before.effective().known_book(&my_codebook).is_err() {
            continue;
        }
        let agreed = eff.consensus.get(unit).filter(|_| !withheld);
        let agreed = agreed.map(|c| c.v.clone());
        let shown = detail.consensus.as_ref();
        let shown = shown.and_then(|chips| codes_of(chips, eff));
        assert_eq!(shown, agreed, "{}", told(&format!("agreed on {unit}")));
    }
}

/// Every node of every codebook.
pub fn nodes(s: &Session) -> Vec<NodeId> {
    let books = s.effective().books.keys();
    let nodes = books.flat_map(|book| s.effective_of(book).nodes.into_keys());
    nodes.collect()
}

/// What there is to decide, in words, to count it.
pub fn kinds(incoming: &Incoming) -> Vec<String> {
    let kind = |c: &Change| {
        let json = serde_json::to_value(c).unwrap();
        let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        [
            word(&json["change"]["about"]),
            word(&json["change"]["part"]),
            word(&json["fate"]["fate"]),
            word(&json["why"]["why"]),
        ]
        .join(" ")
    };
    incoming.changes().map(kind).collect()
}
