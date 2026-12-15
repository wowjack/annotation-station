//! FORMATS §5.8: every worked case of concurrent editing, and the writing rules of §6,
//! with real sessions on a shared folder. "Without seeing each other" means between syncs.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::ids::{CodeId, NodeId};
use annotation_station_core::merge::{StateFlag, UNKNOWN_CODE};
use annotation_station_core::session::{FileStatus, Identity, SaveBlock};
use common::{Folder, coder, create, run, unit};
use serde_json::json;

fn code(id: &NodeId) -> CodeId {
    id.as_code().unwrap().clone()
}

/// Alex renames a code while Bo deletes it: both stand; the code is in the trash under
/// the new name and can be restored.
#[test]
fn rename_while_deleted() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let c = create(&mut alex, 110, "code", "Joy", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "edit_node", "id": c, "name": "Delight"}),
    );
    run(&mut bo, 210, json!({"command": "delete_node", "id": c}));
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    f.sync(&mut alex, 300);
    for s in [&alex, &bo] {
        let node = s.effective().node(&c).unwrap();
        assert!(node.deleted);
        assert_eq!(node.name, "Delight");
        assert_eq!(s.effective().trash[0].nodes, vec![c.clone()]);
    }
    run(&mut alex, 400, json!({"command": "restore_node", "id": c}));
    let node = alex.effective().node(&c).unwrap();
    assert!(node.live);
    assert_eq!(node.name, "Delight");
}

/// Alex applies a code while Bo deletes it: the coding is stored but hidden; it returns
/// if the code is restored.
#[test]
fn apply_while_deleted() {
    let mut f = Folder::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    let c = create(&mut alex, 110, "code", "Joy", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "set_codes", "units": ["u1"], "add": [c]}),
    );
    run(&mut bo, 210, json!({"command": "delete_node", "id": c}));
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    assert!(
        !bo.effective().coders[&a].codes.contains_key(&unit("u1")),
        "hidden while deleted"
    );
    run(&mut bo, 400, json!({"command": "restore_node", "id": c}));
    assert_eq!(
        bo.effective().coders[&a].codes[&unit("u1")].iter().next(),
        Some(&code(&c))
    );
}

/// Bo adds a code under a group while Alex deletes that group: Bo's code stays live under
/// the nearest live ancestor, and returns to the group if the group is restored.
#[test]
fn add_under_a_group_being_deleted() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let outer = create(&mut alex, 110, "group", "Outer", None);
    let g = create(&mut alex, 111, "group", "Affect", Some(&outer));
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    let c = create(&mut bo, 200, "code", "Joy", Some(&g));
    run(&mut alex, 210, json!({"command": "delete_node", "id": g}));
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    let node = bo.effective().node(&c).unwrap();
    assert!(node.live);
    assert_eq!(node.displayed_parent.as_ref(), outer.as_group());
    run(&mut bo, 400, json!({"command": "restore_node", "id": g}));
    assert_eq!(
        bo.effective().node(&c).unwrap().displayed_parent.as_ref(),
        g.as_group()
    );
}

/// Alex moves G1 into G2 while Bo moves G2 into G1: the later move is cancelled; that
/// group shows at top level, flagged, with the other inside it. A later move clears it.
#[test]
fn crossed_moves() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let g1 = create(&mut alex, 110, "group", "G1", None);
    let g2 = create(&mut alex, 111, "group", "G2", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "move_node", "id": g1, "parent": g2}),
    );
    run(
        &mut bo,
        210,
        json!({"command": "move_node", "id": g2, "parent": g1}),
    );
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    let eff = bo.effective();
    assert_eq!(eff.roots, vec![g2.clone()], "Bo's later move is cancelled");
    assert_eq!(
        eff.node(&g1).unwrap().displayed_parent.as_ref(),
        g2.as_group()
    );
    assert!(
        eff.flags
            .contains(&StateFlag::ParentCycle { node: g2.clone() })
    );
    run(&mut bo, 400, json!({"command": "move_node", "id": g2}));
    assert!(
        !bo.effective()
            .flags
            .iter()
            .any(|f| matches!(f, StateFlag::ParentCycle { .. }))
    );
    assert_eq!(bo.effective().roots, vec![g2]);
}

/// Alex merges A into B while Bo merges B into A: the later merge is cancelled.
#[test]
fn crossed_merges() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let a = create(&mut alex, 110, "code", "A", None);
    let b = create(&mut alex, 111, "code", "B", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "merge_code", "from": a, "into": b}),
    );
    run(
        &mut bo,
        210,
        json!({"command": "merge_code", "from": b, "into": a}),
    );
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    let eff = bo.effective();
    assert_eq!(eff.resolve(&code(&a)), Some(&code(&b)));
    assert_eq!(eff.resolve(&code(&b)), Some(&code(&b)));
    assert!(
        eff.flags
            .contains(&StateFlag::MergeCycle { code: code(&b) })
    );
}

/// Alex merges A into B while Bo deletes B: the merge link is ignored while B is deleted.
#[test]
fn merge_into_a_deleted_code() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let a = create(&mut alex, 110, "code", "A", None);
    let b = create(&mut alex, 111, "code", "B", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "merge_code", "from": a, "into": b}),
    );
    run(&mut bo, 210, json!({"command": "delete_node", "id": b}));
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    let eff = bo.effective();
    assert!(eff.node(&a).unwrap().live);
    assert_eq!(eff.resolve(&code(&a)), Some(&code(&a)));
    assert_eq!(eff.resolve(&code(&b)), None);
    run(&mut bo, 400, json!({"command": "restore_node", "id": b}));
    assert_eq!(
        bo.effective().resolve(&code(&a)),
        Some(&code(&b)),
        "the merge holds again"
    );
}

/// Two edits with the same stamp: decided by coder id, then by value bytes.
#[test]
fn equal_stamps() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let c = create(&mut alex, 110, "code", "Joy", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    // Both clocks are at 130 or below, so both renames are stamped exactly 500.
    run(
        &mut alex,
        500,
        json!({"command": "edit_node", "id": c, "name": "From Alex"}),
    );
    run(
        &mut bo,
        500,
        json!({"command": "edit_node", "id": c, "name": "From Bo"}),
    );
    f.sync(&mut alex, 600);
    f.sync(&mut bo, 600);
    f.sync(&mut alex, 600);
    // "bo-…" > "alex-…": Bo's register wins.
    assert_eq!(alex.effective().node(&c).unwrap().name, "From Bo");
    assert_eq!(bo.effective().node(&c).unwrap().name, "From Bo");

    // Two documents of one coder with the same stamp: the higher value bytes win.
    let (mut phone, me) = coder("Cy", &Folder::default(), 100);
    let mut laptop = common::open();
    let comment = run(
        &mut phone,
        100,
        json!({"command": "add_comment", "unit": "u1", "text": "fruit"}),
    )
    .created
    .remove(0);
    let first = phone.own_file_bytes();
    laptop.put_file("x.json", &first, 100);
    laptop
        .set_identity(Identity::Existing { coder: me }, 100, common::entropy(1))
        .unwrap();
    run(
        &mut phone,
        700,
        json!({"command": "edit_comment", "unit": "u1", "comment": comment, "text": "apple"}),
    );
    run(
        &mut laptop,
        700,
        json!({"command": "edit_comment", "unit": "u1", "comment": comment, "text": "banana"}),
    );
    let (p, l) = (phone.own_file_bytes(), laptop.own_file_bytes());
    phone.put_file("laptop.json", &l, 800);
    laptop.put_file("phone.json", &p, 800);
    for s in [&phone, &laptop] {
        let cy = s.identity().unwrap();
        assert_eq!(common::comments(s, cy, "u1"), ["banana"]);
    }
}

/// Alex reorders a group while Bo adds a code to it: Alex's order applies; Bo's code
/// appears at the end, and neither loses anything.
#[test]
fn reorder_while_adding() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let g = create(&mut alex, 110, "group", "G", None);
    let x = create(&mut alex, 111, "code", "X", Some(&g));
    let y = create(&mut alex, 112, "code", "Y", Some(&g));
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "move_node", "id": y, "parent": g, "before": x}),
    );
    let z = create(&mut bo, 210, "code", "Z", Some(&g));
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    f.sync(&mut alex, 300);
    for s in [&alex, &bo] {
        assert_eq!(
            s.effective().children(g.as_group()),
            [y.clone(), x.clone(), z.clone()]
        );
    }
}

/// A coder file is missing: that coder's codings are absent; shared registers fall back
/// to the next-newest entry or to defaults; codes used but defined nowhere are unknown.
#[test]
fn missing_coder_file() {
    let mut f = Folder::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    let c = create(&mut alex, 110, "code", "Joy", None);
    let mine = create(&mut alex, 111, "code", "Only Alex's", None);
    run(
        &mut alex,
        112,
        json!({"command": "set_codes", "units": ["u1"], "add": [c, mine]}),
    );
    f.sync(&mut alex, 120);
    let (mut bo, b) = coder("Bo", &f, 130);
    run(
        &mut bo,
        200,
        json!({"command": "edit_node", "id": c, "name": "Joy (Bo)"}),
    );
    run(
        &mut bo,
        201,
        json!({"command": "set_codes", "units": ["u2"], "add": [c, mine]}),
    );
    run(
        &mut alex,
        210,
        json!({"command": "edit_node", "id": c, "name": "Joy (Alex)"}),
    );
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    assert_eq!(bo.effective().node(&c).unwrap().name, "Joy (Alex)");

    let mut reader = common::open();
    f.load(&mut reader, 400);
    reader.file_gone(&a.file_name());
    let eff = reader.effective();
    assert!(!eff.coders.contains_key(&a), "Alex's codings are absent");
    assert_eq!(
        eff.node(&c).unwrap().name,
        "Joy (Bo)",
        "falls back to Bo's rename"
    );
    let unknown = eff.node(&mine).unwrap();
    assert_eq!(unknown.name, UNKNOWN_CODE);
    assert!(
        eff.flags
            .contains(&StateFlag::UnknownCode { code: code(&mine) })
    );
    assert_eq!(
        eff.coders[&b].codes[&unit("u2")].len(),
        2,
        "still counted as a code"
    );
}

/// A sync client leaves a conflicted copy: it is joined, folded into the next save, never
/// deleted, and reported as redundant once the main file contains it.
#[test]
fn conflicted_copy() {
    let mut f = Folder::default();
    let (mut laptop, me) = coder("Alex", &f, 100);
    f.sync(&mut laptop, 110);
    let mut phone = common::open();
    f.load(&mut phone, 120);
    phone
        .set_identity(
            Identity::Existing { coder: me.clone() },
            120,
            common::entropy(2),
        )
        .unwrap();
    run(
        &mut phone,
        200,
        json!({"command": "add_comment", "unit": "u1", "text": "from the phone"}),
    );
    run(
        &mut laptop,
        210,
        json!({"command": "add_comment", "unit": "u2", "text": "from the laptop"}),
    );
    // Both write alex's file; the sync client keeps the laptop's and renames the phone's.
    let copy = format!("{} (conflicted copy).json", me);
    f.0.insert(copy.clone(), phone.own_file_bytes());
    f.0.insert(me.file_name(), laptop.own_file_bytes());

    let mut laptop2 = common::open();
    f.load(&mut laptop2, 300);
    laptop2
        .set_identity(
            Identity::Existing { coder: me.clone() },
            300,
            common::entropy(3),
        )
        .unwrap();
    let report = |s: &annotation_station_core::session::Session| {
        s.file_reports()
            .into_iter()
            .find(|r| r.name == copy)
            .unwrap()
    };
    assert!(!report(&laptop2).redundant, "not yet in the main file");
    assert!(laptop2.save_plan().write, "the copy must be folded in");
    f.sync(&mut laptop2, 310);
    assert!(f.0.contains_key(&copy), "the app never deletes it");
    assert!(report(&laptop2).redundant);
    assert_eq!(common::comments(&laptop2, &me, "u1"), ["from the phone"]);
    assert_eq!(common::comments(&laptop2, &me, "u2"), ["from the laptop"]);
}

/// A truncated file fails validation and is reported; its last valid content stays in
/// use. A truncated own file blocks saving and is not overwritten.
#[test]
fn truncated_files() {
    let mut f = Folder::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    run(
        &mut alex,
        110,
        json!({"command": "add_comment", "unit": "u1", "text": "kept"}),
    );
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    let full = f.0[&a.file_name()].clone();
    let half = full[..full.len() / 2].to_vec();
    let report = bo.put_file(&a.file_name(), &half, 200);
    assert_eq!(report.status, FileStatus::Invalid);
    assert_eq!(common::comments(&bo, &a, "u1"), ["kept"]);

    let report = alex.put_file(&a.file_name(), &half, 200);
    assert_eq!(report.status, FileStatus::Invalid);
    run(
        &mut alex,
        210,
        json!({"command": "add_comment", "unit": "u2", "text": "in memory"}),
    );
    let plan = alex.save_plan();
    assert!(!plan.write);
    assert_eq!(plan.blocked, Some(SaveBlock::OwnFileInvalid));
    alex.put_file(&a.file_name(), &full, 300);
    assert!(
        alex.save_plan().write,
        "a good read unblocks, and the edit is still there"
    );
    alex.file_unreadable(&a.file_name(), "NotReadableError");
    assert_eq!(alex.save_plan().blocked, Some(SaveBlock::OwnFileUnreadable));
}

/// One machine's clock is behind: stamps continue from the highest stamp seen.
#[test]
fn clock_behind() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 1_000_000);
    let c = create(&mut alex, 1_000_100, "code", "Joy", None);
    f.sync(&mut alex, 1_000_200);
    let (mut bo, _) = coder("Bo", &f, 5); // a clock far behind
    run(
        &mut bo,
        10,
        json!({"command": "edit_node", "id": c, "name": "Seen and renamed"}),
    );
    f.sync(&mut bo, 20);
    f.sync(&mut alex, 1_000_300);
    assert_eq!(alex.effective().node(&c).unwrap().name, "Seen and renamed");
    assert!(bo.clock() > 1_000_100);
}

/// One machine's clock is far ahead: later stamps continue from its value, so edits made
/// after seeing it still win, and readers warn, naming the coder.
#[test]
fn clock_far_ahead() {
    let mut f = Folder::default();
    let far = 10_000_000_000;
    let (mut alex, a) = coder("Alex", &f, far);
    let c = create(&mut alex, far + 10, "code", "Joy", None);
    f.sync(&mut alex, far + 20);
    let (mut bo, _) = coder("Bo", &f, 1_000);
    let project = bo
        .query(&annotation_station_core::query::Query::Project {})
        .unwrap();
    let flags = match project {
        annotation_station_core::query::QueryResult::Project(p) => p.flags,
        _ => unreachable!(),
    };
    assert!(
        flags
            .iter()
            .any(|f| matches!(f, StateFlag::ClockAhead { coder, .. } if coder == &a))
    );
    run(
        &mut bo,
        2_000,
        json!({"command": "edit_node", "id": c, "name": "After seeing"}),
    );
    f.sync(&mut bo, 2_100);
    f.sync(&mut alex, far + 30);
    assert_eq!(alex.effective().node(&c).unwrap().name, "After seeing");
}

/// FORMATS §6: no write without an identity or while a newer version of my file exists;
/// a write only when the bytes differ.
#[test]
fn writing_rules() {
    let f = Folder::default();
    let s = common::open();
    assert_eq!(s.save_plan().blocked, Some(SaveBlock::NoIdentity));

    let (mut alex, a) = coder("Alex", &f, 100);
    assert!(
        alex.save_plan().write,
        "a new coder's file does not exist yet"
    );
    let bytes = alex.own_file_bytes();
    alex.put_file(&a.file_name(), &bytes, 110);
    assert!(!alex.save_plan().write, "quiet once written");

    let text = String::from_utf8(bytes).unwrap();
    let version = annotation_station_core::format::coder::VERSION;
    let newer = text.replace(
        &format!("\"version\": {version}"),
        &format!("\"version\": {}", version + 1),
    );
    let report = alex.put_file("from-a-new-app.json", newer.as_bytes(), 120);
    assert_eq!(report.status, FileStatus::NewerVersion);
    assert_eq!(report.coder.as_ref(), Some(&a));
    assert_eq!(alex.save_plan().blocked, Some(SaveBlock::NewerVersion));
}

/// After crossed moves, moving the inner group out breaks the cycle; the cancelled link
/// must not come back and move the flagged group (only what you move moves).
#[test]
fn breaking_a_cycle_moves_nothing_else() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let g1 = create(&mut alex, 110, "group", "G1", None);
    let g2 = create(&mut alex, 111, "group", "G2", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "move_node", "id": g1, "parent": g2}),
    );
    run(
        &mut bo,
        210,
        json!({"command": "move_node", "id": g2, "parent": g1}),
    );
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    assert_eq!(bo.effective().roots, vec![g2.clone()]);
    run(
        &mut bo,
        400,
        json!({"command": "move_node", "id": g1, "before": g2}),
    );
    let eff = bo.effective();
    assert_eq!(
        eff.roots,
        vec![g1.clone(), g2.clone()],
        "G2 stays at top level"
    );
    assert!(
        !eff.flags
            .iter()
            .any(|f| matches!(f, StateFlag::ParentCycle { .. }))
    );
}

/// After crossed merges, unmerging the code whose merge stood must not bring back the
/// cancelled merge in the other direction.
#[test]
fn unmerging_in_a_crossed_merge_merges_nothing_else() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let a = create(&mut alex, 110, "code", "A", None);
    let b = create(&mut alex, 111, "code", "B", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut alex,
        200,
        json!({"command": "merge_code", "from": a, "into": b}),
    );
    run(
        &mut bo,
        210,
        json!({"command": "merge_code", "from": b, "into": a}),
    );
    f.sync(&mut alex, 300);
    f.sync(&mut bo, 300);
    run(&mut bo, 400, json!({"command": "unmerge_code", "id": a}));
    let eff = bo.effective();
    assert_eq!(eff.resolve(&code(&a)), Some(&code(&a)));
    assert_eq!(
        eff.resolve(&code(&b)),
        Some(&code(&b)),
        "B is not merged into A"
    );
    assert!(eff.merged.is_empty());
}
