//! Codebook files (FORMATS §7): a codebook's structure, names, descriptions and colors,
//! for carrying into another project. Nodes are kept as a flat list, parents before
//! children, so nothing here recurses except the JSON parser, which limits its own depth.

use serde::Deserialize;

use super::coder::MAX_NODES;
use super::json::{exactly, present, push_string};
use super::{FORMAT_VERSION, FormatVersion, parse_versioned};
use crate::error::{CoreError, Result};
use crate::model::{Color, MAX_NODE_NAME, MAX_TEXT, NodeKind, check_text};

/// These files have had the same shape since the first version: a codebook can be carried over
/// from a project that is too old to be opened.
const OLDEST: FormatVersion = FormatVersion { major: 1, minor: 0 };

/// Codebook file size (FORMATS §1.6): 5 MB, counted as 5 × 2^20 bytes.
pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
/// How many groups deep a node can be (FORMATS §1.6); below the JSON parser's own limit.
pub const MAX_DEPTH: usize = 50;

/// One node, in depth-first order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileNode {
    /// The number of groups above it.
    pub depth: usize,
    pub kind: NodeKind,
    pub name: String,
    pub description: String,
    /// `None`: inherited.
    pub color: Option<Color>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    #[serde(rename = "version")]
    _version: serde::de::IgnoredAny,
    nodes: Vec<RawNode>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNode {
    kind: NodeKind,
    name: String,
    description: String,
    #[serde(deserialize_with = "exactly")]
    color: Option<Color>,
    /// Groups have it, codes do not.
    #[serde(default, deserialize_with = "present")]
    children: Option<Vec<RawNode>>,
}

fn check_size(bytes: usize) -> Result<()> {
    if bytes > MAX_FILE_BYTES {
        return Err(CoreError::limit(format!(
            "the codebook file is {bytes} bytes; it can be at most 5 MB"
        )));
    }
    Ok(())
}

fn check_shape(nodes: &[FileNode]) -> Result<()> {
    if nodes.len() > MAX_NODES {
        return Err(CoreError::limit(format!(
            "the codebook has more than {MAX_NODES} nodes"
        )));
    }
    if let Some(deep) = nodes.iter().find(|n| n.depth > MAX_DEPTH) {
        return Err(CoreError::limit(format!(
            "{:?} is more than {MAX_DEPTH} groups deep",
            deep.name
        )));
    }
    Ok(())
}

/// Strict parse.
pub fn parse(bytes: &[u8]) -> Result<Vec<FileNode>> {
    check_size(bytes.len())?;
    let raw: Raw = parse_versioned(bytes, "codebook", OLDEST)?;
    let mut out = Vec::new();
    // The lists being read, outermost first.
    let mut open = vec![raw.nodes.into_iter()];
    while let Some(list) = open.last_mut() {
        let Some(node) = list.next() else {
            open.pop();
            continue;
        };
        let depth = open.len() - 1;
        let invalid = |e: CoreError| CoreError::invalid_file(e.message);
        check_text("A name", &node.name, 1, MAX_NODE_NAME, false).map_err(invalid)?;
        check_text("A description", &node.description, 0, MAX_TEXT, true).map_err(invalid)?;
        match (node.kind, node.children) {
            (NodeKind::Group, Some(children)) => open.push(children.into_iter()),
            (NodeKind::Code, None) => {}
            (NodeKind::Group, None) => {
                return Err(CoreError::invalid_file(format!(
                    "the group {:?} has no \"children\"",
                    node.name
                )));
            }
            (NodeKind::Code, Some(_)) => {
                return Err(CoreError::invalid_file(format!(
                    "the code {:?} has \"children\"; only groups do",
                    node.name
                )));
            }
        }
        out.push(FileNode {
            depth,
            kind: node.kind,
            name: node.name,
            description: node.description,
            color: node.color,
        });
    }
    check_shape(&out)?;
    Ok(out)
}

/// Closes the lists of children deeper than `depth`, innermost first.
fn close(out: &mut String, open: &mut usize, depth: usize) {
    while *open > depth {
        out.push('\n');
        out.push_str(&"  ".repeat(*open + 1));
        out.push_str("]}");
        *open -= 1;
    }
}

/// The file's bytes: one node per line, children indented (FORMATS §7). Fails if
/// [`parse`] would refuse them.
pub fn write(nodes: &[FileNode]) -> Result<Vec<u8>> {
    check_shape(nodes)?;
    let mut out = String::new();
    out.push_str("{\n  \"format\": \"annotation-station/codebook\",\n");
    out.push_str(&format!(
        "  \"version\": \"{FORMAT_VERSION}\",\n  \"nodes\": ["
    ));
    // How many lists of children are open.
    let mut open = 0;
    let mut previous: Option<&FileNode> = None;
    for (i, node) in nodes.iter().enumerate() {
        close(&mut out, &mut open, node.depth);
        if previous.is_some_and(|p| p.depth >= node.depth) {
            out.push(',');
        }
        out.push('\n');
        out.push_str(&"  ".repeat(node.depth + 2));
        out.push_str(match node.kind {
            NodeKind::Group => "{\"kind\": \"group\", \"name\": ",
            NodeKind::Code => "{\"kind\": \"code\", \"name\": ",
        });
        push_string(&mut out, &node.name);
        out.push_str(", \"description\": ");
        push_string(&mut out, &node.description);
        out.push_str(", \"color\": ");
        match &node.color {
            Some(c) => push_string(&mut out, c.as_str()),
            None => out.push_str("null"),
        }
        let has_children = nodes.get(i + 1).is_some_and(|n| n.depth > node.depth);
        match node.kind {
            NodeKind::Code => out.push('}'),
            NodeKind::Group if !has_children => out.push_str(", \"children\": []}"),
            NodeKind::Group => {
                out.push_str(", \"children\": [");
                open += 1;
            }
        }
        previous = Some(node);
    }
    close(&mut out, &mut open, 0);
    out.push_str(if nodes.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    check_size(out.len())?;
    Ok(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use proptest::prelude::*;

    fn node(depth: usize, kind: NodeKind, name: &str) -> FileNode {
        FileNode {
            depth,
            kind,
            name: name.into(),
            description: String::new(),
            color: None,
        }
    }

    #[test]
    fn the_documented_example_is_written_as_documented() {
        let example = r##"{
  "format": "annotation-station/codebook",
  "version": "2.0",
  "nodes": [
    {"kind": "group", "name": "Affect", "description": "", "color": "#e5a50a", "children": [
      {"kind": "code", "name": "Frustration", "description": "Expresses annoyance at the task.", "color": null},
      {"kind": "code", "name": "Joy", "description": "", "color": null}
    ]},
    {"kind": "code", "name": "None", "description": "Nothing applies.", "color": "#9a9996"}
  ]
}
"##;
        let nodes = parse(example.as_bytes()).unwrap();
        assert_eq!(
            nodes.iter().map(|n| n.depth).collect::<Vec<_>>(),
            [0, 1, 1, 0]
        );
        assert_eq!(String::from_utf8(write(&nodes).unwrap()).unwrap(), example);
    }

    #[test]
    fn bad_files_are_refused() {
        let file = |nodes: &str| {
            format!(r#"{{"format":"annotation-station/codebook","version":1,"nodes":{nodes}}}"#)
        };
        let code = |rest: &str| file(&format!(r#"[{{"kind":"code","name":"A"{rest}}}]"#));
        for (text, message) in [
            (code(r#","description":"""#), "missing field `color`"),
            (code(r#","color":null"#), "missing field `description`"),
            (code(r#","description":"","color":"red""#), "not a color"),
            (
                code(r#","description":"","color":null,"id":"c_0000000000""#),
                "unknown field `id`",
            ),
            (
                code(r#","description":"","color":null,"children":[]"#),
                "only groups do",
            ),
            (
                file(r#"[{"kind":"group","name":"G","description":"","color":null}]"#),
                "has no \"children\"",
            ),
            (
                file(r#"[{"kind":"code","name":"","description":"","color":null}]"#),
                "1–200 characters",
            ),
            (
                file(r#"[{"kind":"theme","name":"A","description":"","color":null}]"#),
                "unknown variant",
            ),
            (
                r#"{"format":"annotation-station/units","version":1}"#.into(),
                "of kind \"units\"",
            ),
        ] {
            let e = parse(text.as_bytes()).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidFile, "{text}");
            assert!(e.message.contains(message), "{text} → {}", e.message);
        }
        assert_eq!(
            parse(&vec![b' '; MAX_FILE_BYTES + 1]).unwrap_err().code,
            ErrorCode::LimitExceeded
        );
    }

    #[test]
    fn what_is_too_big_to_read_is_not_written() {
        let many = vec![node(0, NodeKind::Code, "A"); MAX_NODES + 1];
        assert_eq!(write(&many).unwrap_err().code, ErrorCode::LimitExceeded);
        let chain = |groups: usize| -> Vec<FileNode> {
            (0..groups).map(|d| node(d, NodeKind::Group, "G")).collect()
        };
        assert_eq!(
            write(&chain(MAX_DEPTH + 2)).unwrap_err().code,
            ErrorCode::LimitExceeded
        );
        let deepest = chain(MAX_DEPTH + 1);
        assert_eq!(parse(&write(&deepest).unwrap()).unwrap(), deepest);
        let mut long = node(0, NodeKind::Code, "A");
        long.description = "x".repeat(MAX_TEXT);
        assert_eq!(
            write(&vec![long; 600]).unwrap_err().code,
            ErrorCode::LimitExceeded
        );
    }

    #[test]
    fn hostile_nesting_is_an_error_not_a_crash() {
        let open = r#"{"kind":"group","name":"G","description":"","color":null,"children":["#;
        let text = format!(
            r#"{{"format":"annotation-station/codebook","version":1,"nodes":[{}"#,
            open.repeat(60_000)
        );
        assert!(parse(text.as_bytes()).is_err());
    }

    prop_compose! {
        /// A well-formed depth-first list: each node at most one deeper than a group
        /// before it.
        fn tree()(steps in prop::collection::vec(
            (0usize..6, any::<bool>(), "[^\\p{Cc}]{0,8}x", "[a-z\n\"\\\\]{0,12}", any::<bool>()),
            0..40,
        )) -> Vec<FileNode> {
            let mut out: Vec<FileNode> = Vec::new();
            for (depth, group, name, description, colored) in steps {
                let max = out.last().map_or(0, |p| p.depth + usize::from(p.kind == NodeKind::Group));
                out.push(FileNode {
                    depth: depth.min(max),
                    kind: if group { NodeKind::Group } else { NodeKind::Code },
                    name,
                    description,
                    color: colored.then(|| Color::parse("#0a1b2c").unwrap()),
                });
            }
            out
        }
    }

    proptest! {
        #[test]
        fn written_files_read_back(nodes in tree()) {
            prop_assert_eq!(parse(&write(&nodes).unwrap()).unwrap(), nodes);
        }

        #[test]
        fn arbitrary_nodes_members_never_panic(s in "[\\[\\]{}\",:a-z0-9 ]{0,200}") {
            let text = format!(
                r#"{{"format":"annotation-station/codebook","version":1,"nodes":{s}}}"#
            );
            let _ = parse(text.as_bytes());
        }
    }
}
