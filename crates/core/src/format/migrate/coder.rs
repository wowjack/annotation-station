//! Older versions of coder files (FORMATS §4.7).
//!
//! - Version 1 had shared views and no setup.
//! - Version 2 had one codebook, in top-level members.
//! - Version 3 is version 4 without the setup's `filters`.
//! - Version 4 had one note per unit instead of comments.
//! - Version 5 is 2.0 with a number for its version.

use serde_json::{Map, Value, json};

use super::{Conversion, Members, Step, take, typed};
use crate::error::{CoreError, Result};
use crate::format::coder::note_comment;
use crate::format::version::FileVersion;
use crate::ids::{CodebookId, CoderId, UnitId};
use crate::model::Reg;

pub(crate) const CONVERSION: Conversion = Conversion {
    last_legacy: 5,
    check: Some(check),
    steps: &[
        Step {
            to: FileVersion::Legacy(2),
            run: drop_views,
        },
        Step {
            to: FileVersion::Legacy(3),
            run: one_codebook,
        },
        Step {
            to: FileVersion::Legacy(5),
            run: notes_to_comments,
        },
    ],
};

fn non_empty(value: Option<&Value>) -> bool {
    value.is_some_and(|v| v.as_array().is_none_or(|l| !l.is_empty()))
}

/// Each version has only its own members.
fn check(members: &Members, version: FileVersion) -> Result<()> {
    let FileVersion::Legacy(v) = version else {
        return Ok(());
    };
    let has = |name: &str| members.contains_key(name);
    let units: Vec<&Map<String, Value>> = members
        .get("units")
        .and_then(Value::as_object)
        .map(|u| u.values().filter_map(Value::as_object).collect())
        .unwrap_or_default();
    let in_units = |name: &str| units.iter().any(|u| u.contains_key(name));
    let filters = members
        .get("setup")
        .and_then(|s| s.get("v"))
        .and_then(|s| s.get("filters"));
    let comments = units.iter().any(|u| {
        u.get("comments")
            .is_some_and(|c| c.as_object().is_none_or(|m| !m.is_empty()))
    });
    let rules = [
        ("setup", has("setup"), v >= 2),
        ("views", has("views"), v == 1),
        ("codebook", has("codebook"), v <= 2),
        ("root_children", has("root_children"), v <= 2),
        ("consensus", has("consensus"), v <= 2),
        ("uses", has("uses"), v >= 3),
        ("codebooks", has("codebooks"), v >= 3),
        ("setup.filters", non_empty(filters), v >= 4),
        ("units[…].codebook", in_units("codebook"), v >= 3),
        ("units[…].note", in_units("note"), v <= 4),
        ("units[…].comments", comments, v >= 5),
    ];
    match rules
        .iter()
        .find(|(_, present, allowed)| *present && !allowed)
    {
        Some((member, ..)) => Err(CoreError::invalid_file(format!(
            "unknown field `{member}` in version {v} of this file"
        ))),
        None => Ok(()),
    }
}

/// Version 1 → 2: shared views gave way to the setup.
fn drop_views(members: &mut Members, losses: &mut Vec<String>) -> Result<()> {
    let views = take(members, "views")?;
    let live = views
        .as_ref()
        .and_then(Value::as_object)
        .is_some_and(|m| m.values().any(|r| r.get("v").is_some_and(|v| !v.is_null())));
    if live {
        losses.push("The views this coder shared are not kept.".to_owned());
    }
    Ok(())
}

/// Version 2 → 3: the one codebook becomes the original codebook among several.
fn one_codebook(members: &mut Members, _: &mut Vec<String>) -> Result<()> {
    let nodes = take(members, "codebook")?;
    let root_children = take(members, "root_children")?;
    let consensus = take(members, "consensus")?;
    let filled = |v: &Option<Value>| {
        v.as_ref()
            .is_some_and(|v| v.as_object().is_none_or(|m| !m.is_empty()))
    };
    if !(filled(&nodes) || root_children.is_some() || filled(&consensus)) {
        return Ok(());
    }
    let mut original = Map::new();
    if let Some(root_children) = root_children {
        original.insert("root_children".into(), root_children);
    }
    original.insert("nodes".into(), nodes.unwrap_or_else(|| json!({})));
    original.insert("consensus".into(), consensus.unwrap_or_else(|| json!({})));
    let mut codebooks = Map::new();
    codebooks.insert(CodebookId::original().to_string(), Value::Object(original));
    members.insert("codebooks".into(), Value::Object(codebooks));
    Ok(())
}

/// Version 4 → 5: a coder's note on a unit is their comment there. A note emptied is that
/// comment deleted, so a copy of the file from before it was emptied does not bring it back.
fn notes_to_comments(members: &mut Members, _: &mut Vec<String>) -> Result<()> {
    let coder: CoderId = typed("coder", members.get("coder").cloned().unwrap_or_default())?;
    let Some(units) = members.get_mut("units").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    for (unit, regs) in units.iter_mut() {
        let Some(regs) = regs.as_object_mut() else {
            continue;
        };
        let Some(note) = take(regs, "note")? else {
            continue;
        };
        let note: Reg<String> = typed("a note", note)?;
        let unit: UnitId = typed("a unit id", Value::String(unit.clone()))?;
        let mut comment = json!({"text": note.v, "posted": note.t});
        if note.v.is_empty()
            && let Some(c) = comment.as_object_mut()
        {
            c.insert("deleted".into(), Value::Bool(true));
        }
        let mut comments = Map::new();
        comments.insert(
            note_comment(&coder, &unit).to_string(),
            json!({"t": note.t, "v": comment}),
        );
        regs.insert("comments".into(), Value::Object(comments));
    }
    Ok(())
}
