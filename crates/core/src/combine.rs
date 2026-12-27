//! Merging two copies of one project that were coded apart (SPEC §3.7): everybody's work from
//! both, in one project. `merge` settles differences by taking the latest change; that suits a
//! team that shares a folder, but here nobody has seen the other copy. So the result is worked
//! out first and then held against each copy: if anything in either would come out different,
//! nothing is merged and the error says what.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::error::{CoreError, ErrorCode, Result};
use crate::export::{Exported, bundle};
use crate::format::ProjectFile;
use crate::format::coder::{self, CoderDoc};
use crate::ids::{CodebookId, CoderId, GroupId, NodeId, slug, truncate};
use crate::merge::{Effective, Node};
use crate::model::{Dataset, MAX_TIME_MS};
use crate::session::Session;
use crate::setup::{Setup, name_key};

/// Differences listed in an error; the others are counted.
const MAX_LISTED: usize = 20;

/// A project's `.zip` and what to call it in messages.
#[derive(Debug, Clone, Copy)]
pub struct NamedBundle<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

/// What is in the merged project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CombineReport {
    pub project: String,
    pub coders: Vec<CombinedCoder>,
    /// What was not taken over from both as it is, though nobody's work is lost by it.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CombinedCoder {
    pub id: CoderId,
    pub name: String,
    pub units_coded: usize,
    /// The files that this coder's work is in.
    pub from: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Combined {
    pub file: Exported,
    pub report: CombineReport,
}

/// One of the two copies.
struct Copy {
    name: String,
    session: Session,
    docs: BTreeMap<CoderId, CoderDoc>,
}

impl Copy {
    fn open(name: String, bytes: &[u8]) -> Result<(Self, Vec<ProjectFile>)> {
        let named = |e: CoreError| CoreError {
            message: format!("{name}: {}", e.message),
            ..e
        };
        let files = bundle::unpack(bytes).map_err(named)?;
        let session = session_of(&files).map_err(named)?;
        let docs = documents(&session);
        Ok((
            Self {
                name,
                session,
                docs,
            },
            files,
        ))
    }

    /// Its state seen through each of its codebooks.
    fn states(&self) -> BTreeMap<CodebookId, Effective> {
        (self.session.effective().books.values())
            .filter(|b| !b.unknown)
            .map(|b| (b.id.clone(), self.session.effective_of(&b.id)))
            .collect()
    }
}

/// "the code" or, when the project has several codebooks, "the code in codebook X".
fn in_book(eff: &Effective, several: bool) -> String {
    match eff.book() {
        Some(book) if several => format!(" in the codebook \"{}\"", truncate(&book.name)),
        _ => String::new(),
    }
}

fn documents(session: &Session) -> BTreeMap<CoderId, CoderDoc> {
    let docs = session.documents().into_iter();
    docs.map(|d| (d.coder.clone(), d.into_owned())).collect()
}

/// Opens files as `bundle::unpack` gives them, `project.json` and the units first.
fn session_of(files: &[ProjectFile]) -> Result<Session> {
    let [project, units, coders @ ..] = files else {
        return Err(CoreError::invalid_file("files are missing"));
    };
    let mut session = Session::open(&project.bytes, &units.bytes)?;
    add(&mut session, "", coders);
    Ok(session)
}

/// Adds coder files that were checked before. What several say of one coder is joined.
fn add(session: &mut Session, prefix: &str, coders: &[ProjectFile]) {
    for file in coders {
        // The latest time there is: nobody's clock is ahead of it.
        session.put_file(&format!("{prefix}{}", file.path), &file.bytes, MAX_TIME_MS);
    }
}

/// `"a"`, `"b"` and 3 more.
fn some_of(names: &[String]) -> String {
    let shown: Vec<String> = (names.iter().take(3))
        .map(|n| format!("\"{}\"", truncate(n)))
        .collect();
    match names.len().saturating_sub(shown.len()) {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

fn refuse(problems: &[String]) -> CoreError {
    let mut message = String::from("These projects cannot be merged. Nothing was changed.");
    for problem in problems.iter().take(MAX_LISTED) {
        message.push_str("\n• ");
        message.push_str(problem);
    }
    if let more @ 1.. = problems.len().saturating_sub(MAX_LISTED) {
        message.push_str(&format!("\n• … and {more} more differences"));
    }
    CoreError::new(ErrorCode::CannotMerge, message)
}

/// Both projects as one, or every reason why not.
pub fn combine(a: NamedBundle, b: NamedBundle) -> Result<Combined> {
    let (mut first, mut second) = (truncate(a.name), truncate(b.name));
    if first == second {
        first.push_str(" (first)");
        second.push_str(" (second)");
    }
    let (a, a_files) = Copy::open(first, a.bytes)?;
    let (b, b_files) = Copy::open(second, b.bytes)?;

    let problems = different_projects(&a, &b);
    if !problems.is_empty() {
        return Err(refuse(&problems));
    }
    let mut merged = session_of(&a_files)?;
    add(&mut merged, "other/", b_files.get(2..).unwrap_or_default());
    let docs = documents(&merged);
    let (mut problems, mut notes) = same_coders(&a, &b);
    for (copy, other) in [(&a, &b), (&b, &a)] {
        if problems.is_empty() && docs == copy.docs {
            return Err(refuse(&[format!(
                "Everything in {} is already in {}. Is it the right file?",
                other.name, copy.name
            )]));
        }
    }
    let (a_states, b_states) = (a.states(), b.states());
    problems.extend(doubled_names(&a_states, &b_states));
    for (copy, states) in [(&a, &a_states), (&b, &b_states)] {
        problems.extend(changes(copy, states, &merged, &docs));
        for (id, was) in states {
            if order_differs(was, &merged.effective_of(id)) {
                notes.push(format!(
                    "Some codes or groups{} are in another order than in {}.",
                    in_book(was, states.len() > 1),
                    copy.name
                ));
            }
        }
    }
    if !problems.is_empty() {
        return Err(refuse(&problems));
    }

    let project = merged.project().name.clone();
    let coders = docs.keys().filter_map(|id| {
        let state = merged.effective().coders.get(id)?;
        Some(CombinedCoder {
            id: id.clone(),
            name: state.name.clone(),
            units_coded: state.codes.len() + state.elsewhere.len(),
            from: [&a, &b]
                .iter()
                .filter(|copy| copy.docs.contains_key(id))
                .map(|copy| copy.name.clone())
                .collect(),
        })
    });
    Ok(Combined {
        report: CombineReport {
            coders: coders.collect(),
            notes,
            project: project.clone(),
        },
        file: Exported {
            name: format!("{}-merged.zip", slug(&project, "project")),
            mime: "application/zip",
            bytes: bundle::pack(&merged.project_files())?,
        },
    })
}

/// Why these are not two copies of one project with the same data.
fn different_projects(a: &Copy, b: &Copy) -> Vec<String> {
    let (p, q) = (a.session.project(), b.session.project());
    let mut out = different_data(a, b);
    if p.project != q.project {
        out.insert(
            0,
            format!(
                "They are two projects, not two copies of one: {} is \"{}\" ({}), {} is \"{}\" ({}). \
                 A code of one project is never the same as a code of another, even if it has \
                 the same name{}. Reviewers have to start from the same project file.",
                a.name,
                truncate(&p.name),
                p.project,
                b.name,
                truncate(&q.name),
                q.project,
                if out.is_empty() {
                    " and the data is the same, as it is here"
                } else {
                    ""
                }
            ),
        );
        return out;
    }
    if p.name != q.name {
        out.push(format!(
            "The project is called \"{}\" in {} and \"{}\" in {}.",
            truncate(&p.name),
            a.name,
            truncate(&q.name),
            b.name
        ));
    }
    if (p.created, &p.import) != (q.created, &q.import) {
        out.push(
            "Their project.json files say different things about how the project was made.".into(),
        );
    }
    out
}

fn different_data(a: &Copy, b: &Copy) -> Vec<String> {
    let (x, y) = (a.session.dataset(), b.session.dataset());
    let mut out = Vec::new();
    if x.fields() != y.fields() {
        let only = |p: &Dataset, q: &Dataset| -> Vec<String> {
            let there: BTreeSet<&String> = q.fields().iter().collect();
            let missing = p.fields().iter().filter(|f| !there.contains(f));
            missing.cloned().collect()
        };
        let sides = [(only(x, y), a), (only(y, x), b)];
        for (fields, copy) in &sides {
            if !fields.is_empty() {
                out.push(format!(
                    "Columns of the data that are only in {}: {}.",
                    copy.name,
                    some_of(fields)
                ));
            }
        }
        if out.is_empty() {
            out.push("The columns of the data are in a different order.".into());
        }
        return out;
    }
    for (p, q, copy) in [(x, y, a), (y, x, b)] {
        let missing: Vec<String> = (p.units().iter())
            .filter(|u| q.unit(&u.id).is_none())
            .map(|u| u.id.to_string())
            .collect();
        if !missing.is_empty() {
            out.push(format!(
                "Units that are only in {}: {}.",
                copy.name,
                some_of(&missing)
            ));
        }
    }
    let differing: Vec<String> = (x.units().iter())
        .filter(|u| y.unit(&u.id).is_some_and(|v| v.values != u.values))
        .map(|u| u.id.to_string())
        .collect();
    if !differing.is_empty() {
        out.push(format!(
            "Units whose data is not the same: {}.",
            some_of(&differing)
        ));
    }
    if out.is_empty() && x.units() != y.units() {
        out.push("The units are in a different order.".into());
    }
    out
}

/// Every register in a document by its path, with its stamp and value.
fn registers(doc: &CoderDoc) -> Result<BTreeMap<String, (u64, Value)>> {
    fn walk(path: String, value: Value, out: &mut BTreeMap<String, (u64, Value)>) {
        let Value::Object(mut members) = value else {
            return;
        };
        if let Some(t) = members.get("t").and_then(Value::as_u64) {
            let v = members.remove("v").unwrap_or_default();
            out.insert(path, (t, v));
            return;
        }
        for (key, member) in members {
            walk(format!("{path}/{key}"), member, out);
        }
    }
    let value = serde_json::from_slice(&coder::write(doc))
        .map_err(|e| CoreError::invalid_file(e.to_string()))?;
    let mut out = BTreeMap::new();
    walk(String::new(), value, &mut out);
    Ok(out)
}

/// Whether `new` is `old` after its coder went on. The app stamps every change later than
/// all it has seen, so everything that differs has to be later than all of `old`.
fn goes_on_from(new: &CoderDoc, old: &CoderDoc) -> Result<bool> {
    let (after, before) = (registers(new)?, registers(old)?);
    let last = old.max_stamp();
    Ok(before.keys().all(|path| after.contains_key(path))
        && after
            .iter()
            .all(|(path, reg)| before.get(path) == Some(reg) || reg.0 > last))
}

/// Coders who are in both copies: fine if one has their earlier work, which the merge then
/// replaces by the later.
fn same_coders(a: &Copy, b: &Copy) -> (Vec<String>, Vec<String>) {
    let (mut problems, mut notes) = (Vec::new(), Vec::new());
    for (id, x) in &a.docs {
        let Some(y) = b.docs.get(id).filter(|y| *y != x) else {
            continue;
        };
        let name = truncate(&x.name.v);
        let newer = if goes_on_from(x, y).unwrap_or(false) {
            a
        } else if goes_on_from(y, x).unwrap_or(false) {
            b
        } else {
            problems.push(format!(
                "\"{name}\" ({id}) went on separately in both files, so one would overwrite the \
                 other. If these are two people, each has to join the project under their own name."
            ));
            continue;
        };
        notes.push(format!(
            "\"{name}\" is in both files. The merged project has their later work, from {}.",
            newer.name
        ));
    }
    (problems, notes)
}

fn kind(id: &NodeId) -> &'static str {
    match id {
        NodeId::Code(_) => "code",
        NodeId::Group(_) => "group",
    }
}

/// Codes and groups that were added to one codebook in each copy under the same name. They
/// would be two in the merged project, and coders who mean the same would count as
/// disagreeing.
fn doubled_names(
    a: &BTreeMap<CodebookId, Effective>,
    b: &BTreeMap<CodebookId, Effective>,
) -> Vec<String> {
    let added = |eff: &Effective, other: &Effective| -> BTreeMap<(&'static str, String), String> {
        (eff.nodes.values())
            .filter(|n| n.live && !n.placeholder && !known(other, &n.id))
            .map(|n| ((kind(&n.id), name_key(&n.name)), n.name.clone()))
            .collect()
    };
    let mut out = Vec::new();
    for (id, x) in a {
        let Some(y) = b.get(id) else { continue };
        let there = added(y, x);
        for ((kind, _), name) in added(x, y) {
            if there.contains_key(&(kind, name_key(&name))) {
                out.push(format!(
                    "Both files have a new {kind} called \"{}\"{}, and they would be two different \
                     ones. Rename it in one file; after merging, a code can be merged into another \
                     in the codebook.",
                    truncate(&name),
                    in_book(x, a.len() > 1)
                ));
            }
        }
    }
    out
}

fn known(eff: &Effective, id: &NodeId) -> bool {
    eff.nodes.get(id).is_some_and(|n| !n.placeholder)
}

/// What somebody who has `copy` would find changed in the merged project.
fn changes(
    copy: &Copy,
    states: &BTreeMap<CodebookId, Effective>,
    merged: &Session,
    docs: &BTreeMap<CoderId, CoderDoc>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (id, was) in states {
        out.extend(book_changes(
            copy,
            was,
            &merged.effective_of(id),
            docs,
            states.len() > 1,
        ));
    }

    let parts = setup_changes(copy.session.setup().0, merged.setup().0);
    if !parts.is_empty() {
        out.push(format!(
            "What the columns are for (in Project info) is not the same as in {}: {}.",
            copy.name,
            parts.join(", ")
        ));
    }

    out
}

/// The parts of the setup that differ, in words. Every member is named, so that a new one
/// cannot be forgotten here.
fn setup_changes(before: &Setup, after: &Setup) -> Vec<&'static str> {
    let Setup {
        group_by,
        order,
        show,
        codes,
        layout,
        page_size,
        filters,
    } = before;
    let parts = [
        ("grouping", *group_by != after.group_by),
        ("order", *order != after.order),
        ("columns shown", *show != after.show),
        ("codes in the data", *codes != after.codes),
        ("layout", *layout != after.layout),
        ("page size", *page_size != after.page_size),
        ("starting filters", *filters != after.filters),
    ];
    (parts.into_iter().filter(|p| p.1)).map(|p| p.0).collect()
}

/// What would change in one codebook of `copy`.
fn book_changes(
    copy: &Copy,
    was: &Effective,
    is: &Effective,
    docs: &BTreeMap<CoderId, CoderDoc>,
    several: bool,
) -> Vec<String> {
    let mut out = Vec::new();
    let place = in_book(was, several);
    if let (Some(x), Some(y)) = (was.book(), is.book()) {
        if x.name != y.name {
            out.push(format!(
                "The codebook \"{}\" of {} would be called \"{}\".",
                truncate(&x.name),
                copy.name,
                truncate(&y.name)
            ));
        }
        if x.locked() != y.locked() {
            out.push(format!(
                "The codebook \"{}\" of {} would be {}.",
                truncate(&x.name),
                copy.name,
                if y.locked() { "locked" } else { "unlocked" }
            ));
        }
    }
    for node in was.nodes.values().filter(|n| !n.placeholder) {
        if let Some(now) = is.nodes.get(&node.id) {
            for change in node_changes(was, node, is, now) {
                out.push(format!(
                    "The {} \"{}\"{place} of {} {change}.",
                    kind(&node.id),
                    truncate(&node.name),
                    copy.name
                ));
            }
        }
    }

    let units: Vec<String> = (was.consensus.iter())
        .filter(|(unit, c)| is.consensus.get(*unit).map(|m| &m.codes) != Some(&c.codes))
        .map(|(unit, _)| unit.to_string())
        .collect();
    if !units.is_empty() {
        out.push(format!(
            "The consensus{place} of {} would change for units {}.",
            copy.name,
            some_of(&units)
        ));
    }

    // The same documents can still mean something else next to the other copy's codebook.
    for (id, state) in &was.coders {
        if copy.docs.contains_key(id)
            && copy.docs.get(id) == docs.get(id)
            && is.coders.get(id) != Some(state)
        {
            out.push(format!(
                "The codes that \"{}\" applied{place} in {} would not stay the same.",
                truncate(&state.name),
                copy.name
            ));
        }
    }
    out
}

fn node_changes(was: &Effective, old: &Node, is: &Effective, new: &Node) -> Vec<String> {
    let name_of = |id: &NodeId| is.node(id).map_or_else(String::new, |n| truncate(&n.name));
    let group = |g: &Option<GroupId>| {
        g.as_ref().map_or_else(
            || "the top level".to_owned(),
            |g| format!("the group \"{}\"", name_of(&NodeId::Group(g.clone()))),
        )
    };
    if old.deleted != new.deleted {
        return vec![if new.deleted {
            "would be deleted".into()
        } else {
            "is deleted there and would come back".into()
        }];
    }
    let mut out = Vec::new();
    if old.name != new.name {
        out.push(format!("would be renamed \"{}\"", truncate(&new.name)));
    }
    if old.description != new.description {
        out.push("would get another description".into());
    }
    if old.own_color != new.own_color {
        out.push("would get another color".into());
    }
    if let Some(code) = old.id.as_code()
        && was.resolve(code) != is.resolve(code)
    {
        out.push(match is.resolve(code) {
            Some(into) if into != code => format!(
                "would be merged into \"{}\"",
                name_of(&NodeId::Code(into.clone()))
            ),
            _ => "is merged into another there and would not be any more".into(),
        });
    } else if old.displayed_parent != new.displayed_parent {
        out.push(format!("would move to {}", group(&new.displayed_parent)));
    }
    out
}

fn order_differs(was: &Effective, is: &Effective) -> bool {
    let before = was.displayed();
    let there: BTreeSet<&NodeId> = before.iter().collect();
    let after = is.displayed();
    !before
        .iter()
        .eq(after.iter().filter(|id| there.contains(id)))
}
