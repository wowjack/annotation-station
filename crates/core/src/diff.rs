//! What changed between two texts (`crates/core/ARCHITECTURE.md` §14): line by line, for the
//! `diff-prev` renderer, and word by word, for two versions of a description or a comment.
//!
//! A line ends at `\n` or `\r\n`; the ending is not part of the line, so texts differing
//! only in line endings, or in a final newline, compare equal. The diff is Myers' (via
//! `similar`), with no deadline: the core reads no clock, so the same inputs always give
//! the same result. Its time instead is bounded by the input limits: Myers is slowest on
//! long texts made of a few repeated lines, and at the line limit that case takes about
//! 0.2 s natively (SECURITY.md T14).

use serde::Serialize;
use similar::{Algorithm, DiffTag as Op};

use crate::error::CoreError;

/// Each input may be at most this many bytes.
pub const MAX_DIFF_BYTES: usize = 2 * 1024 * 1024;
/// Each input may have at most this many lines.
pub const MAX_DIFF_LINES: usize = 50_000;

/// What happened to a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum DiffTag {
    Equal,
    Delete,
    Insert,
}

/// One line of a unified diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct DiffLine {
    pub tag: DiffTag,
    /// 1-based line number in the old text (`equal` and `delete` lines).
    pub old_line: Option<u32>,
    /// 1-based line number in the new text (`equal` and `insert` lines).
    pub new_line: Option<u32>,
    /// The line, without its ending.
    pub text: String,
}

/// The lines of `old` and `new` in unified order: within a changed block, deletions come
/// before insertions.
pub fn lines(old: &str, new: &str) -> Result<Vec<DiffLine>, CoreError> {
    for (side, text) in [("old", old), ("new", new)] {
        if text.len() > MAX_DIFF_BYTES {
            return Err(CoreError::limit(format!(
                "A text to compare is larger than {} MB.",
                MAX_DIFF_BYTES >> 20
            ))
            .with("side", side)
            .with("bytes", text.len()));
        }
    }
    let a = split(old);
    let b = split(new);
    for (side, list) in [("old", &a), ("new", &b)] {
        if list.len() > MAX_DIFF_LINES {
            return Err(CoreError::limit(format!(
                "A text to compare has more than {MAX_DIFF_LINES} lines."
            ))
            .with("side", side)
            .with("lines", list.len()));
        }
    }
    let mut out = Vec::with_capacity(a.len().max(b.len()));
    for op in similar::capture_diff_slices(Algorithm::Myers, &a, &b) {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        match tag {
            Op::Equal => {
                for (i, j) in old_range.zip(new_range) {
                    out.push(line(DiffTag::Equal, Some(i), Some(j), b.get(j)));
                }
            }
            Op::Delete | Op::Insert | Op::Replace => {
                for i in old_range {
                    out.push(line(DiffTag::Delete, Some(i), None, a.get(i)));
                }
                for j in new_range {
                    out.push(line(DiffTag::Insert, None, Some(j), b.get(j)));
                }
            }
        }
    }
    Ok(out)
}

/// A piece of a text, and whether the other text has something else there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct DiffPiece {
    pub text: String,
    pub differs: bool,
}

/// Two texts in pieces, which put together are the texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct DiffWords {
    pub old: Vec<DiffPiece>,
    pub new: Vec<DiffPiece>,
}

/// Marks where two texts differ. What is between words does not count.
pub fn words(old: &str, new: &str) -> Result<DiffWords, CoreError> {
    let split = |side: &str, text| {
        split_words(text, MAX_DIFF_LINES).ok_or_else(|| {
            CoreError::limit("A text is too long to be compared word by word.")
                .with("side", side)
                .with("bytes", str::len(text))
        })
    };
    let (a, b) = (split("old", old)?, split("new", new)?);
    let keys =
        |words: &[&str]| -> Vec<String> { words.iter().map(|w| w.trim().to_owned()).collect() };
    let mut out = DiffWords {
        old: Vec::new(),
        new: Vec::new(),
    };
    for op in similar::capture_diff_slices(Algorithm::Myers, &keys(&a), &keys(&b)) {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        let differs = tag != Op::Equal;
        for (words, range, pieces) in [(&a, old_range, &mut out.old), (&b, new_range, &mut out.new)]
        {
            let text: String = words.get(range).into_iter().flatten().copied().collect();
            match pieces.last_mut() {
                Some(last) if last.differs == differs => last.text.push_str(&text),
                _ if text.is_empty() => {}
                _ => pieces.push(DiffPiece { text, differs }),
            }
        }
    }
    Ok(out)
}

/// The words of a text and the signs between them, each with the space after it and the first also
/// with that before it; `None` if there are more than `max`, or the text is too large to look.
fn split_words(text: &str, max: usize) -> Option<Vec<&str>> {
    if text.len() > MAX_DIFF_BYTES {
        return None;
    }
    let mut starts = Vec::new();
    // The last character, once there was one that is not a space.
    let mut before: Option<char> = None;
    for (at, c) in text.char_indices() {
        let goes_on = match before {
            None => !starts.is_empty(),
            Some(_) if c.is_whitespace() => true,
            Some(last) => c.is_alphanumeric() && last.is_alphanumeric(),
        };
        if !goes_on {
            if starts.len() == max {
                return None;
            }
            starts.push(at);
        }
        before = before.map(|_| c).or((!c.is_whitespace()).then_some(c));
    }
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    let words = starts.iter().zip(ends);
    Some(words.filter_map(|(from, to)| text.get(*from..to)).collect())
}

/// The lines of a text, without their endings. An empty text has no lines.
fn split(text: &str) -> Vec<&str> {
    let lines = text.split_inclusive('\n').map(|line| {
        let Some(ended) = line.strip_suffix('\n') else {
            return line;
        };
        ended.strip_suffix('\r').unwrap_or(ended)
    });
    lines.collect()
}

fn line(tag: DiffTag, old: Option<usize>, new: Option<usize>, text: Option<&&str>) -> DiffLine {
    // Line numbers fit in u32: an input is at most 2 MB, so it has fewer than 2^22 lines.
    let number = |i: usize| u32::try_from(i + 1).unwrap_or(u32::MAX);
    DiffLine {
        tag,
        old_line: old.map(number),
        new_line: new.map(number),
        text: text.map_or_else(String::new, |t| (*t).to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    /// The diff as `" a"`, `"-b"`, `"+c"` lines, like a unified diff body.
    fn show(old: &str, new: &str) -> Vec<String> {
        lines(old, new)
            .unwrap()
            .into_iter()
            .map(|l| {
                let mark = match l.tag {
                    DiffTag::Equal => ' ',
                    DiffTag::Delete => '-',
                    DiffTag::Insert => '+',
                };
                format!("{mark}{}", l.text)
            })
            .collect()
    }

    #[test]
    fn marks_added_removed_and_kept_lines() {
        let old = "def f(x):\n    return x\n\nprint(f(1))\n";
        let new = "def f(x):\n    y = x * 2\n    return y\n\nprint(f(1))\n";
        assert_eq!(
            show(old, new),
            [
                " def f(x):",
                "-    return x",
                "+    y = x * 2",
                "+    return y",
                " ",
                " print(f(1))"
            ]
        );
    }

    #[test]
    fn numbers_lines_on_each_side() {
        let got = lines("a\nb\nc", "a\nc\nd").unwrap();
        let numbers: Vec<_> = got
            .iter()
            .map(|l| (l.tag, l.old_line, l.new_line))
            .collect();
        assert_eq!(
            numbers,
            [
                (DiffTag::Equal, Some(1), Some(1)),
                (DiffTag::Delete, Some(2), None),
                (DiffTag::Equal, Some(3), Some(2)),
                (DiffTag::Insert, None, Some(3)),
            ]
        );
    }

    #[test]
    fn line_endings_and_a_final_newline_do_not_count() {
        assert_eq!(show("a\r\nb\r\n", "a\nb"), [" a", " b"]);
        assert_eq!(show("a\nb\n", "a\nb"), [" a", " b"]);
    }

    #[test]
    fn a_lone_carriage_return_is_part_of_the_line() {
        assert_eq!(show("a\rb", "a\rb"), [" a\rb"]);
        assert_eq!(show("a\rb", "a"), ["-a\rb", "+a"]);
    }

    /// Also as the last character: only `\r\n` ends a line, and what follows the last one has no
    /// ending.
    #[test]
    fn a_carriage_return_at_the_end_is_part_of_the_line() {
        assert_eq!(show("a\r", "a"), ["-a\r", "+a"]);
        assert_eq!(show("\r", ""), ["-\r"]);
        assert_eq!(show("a\nb\r", "a\nb"), [" a", "-b\r", "+b"]);
        assert_eq!(show("a\r\n", "a"), [" a"]);
        assert_eq!(show("a\r\r\n", "a\r"), [" a\r"]);
    }

    #[test]
    fn empty_texts_have_no_lines() {
        assert!(lines("", "").unwrap().is_empty());
        assert_eq!(show("", "x\ny"), ["+x", "+y"]);
        assert_eq!(show("x\n", ""), ["-x"]);
        // A single newline is one empty line.
        assert_eq!(show("\n", ""), ["-"]);
    }

    /// Both texts with what differs in brackets.
    fn marked(old: &str, new: &str) -> [String; 2] {
        let words = words(old, new).unwrap();
        for (pieces, text) in [(&words.old, old), (&words.new, new)] {
            let whole: String = pieces.iter().map(|p| p.text.as_str()).collect();
            assert_eq!(whole, text);
        }
        [words.old, words.new].map(|pieces| {
            let marked = pieces.into_iter().map(|p| {
                if p.differs {
                    format!("[{}]", p.text)
                } else {
                    p.text
                }
            });
            marked.collect()
        })
    }

    #[test]
    fn marks_the_words_that_differ() {
        assert_eq!(
            marked(
                "Blocked by the tool.",
                "Blocked by a slow tool, and says so."
            ),
            [
                "Blocked by [the ]tool.",
                "Blocked by [a slow ]tool[, and says so]."
            ]
        );
        assert_eq!(marked("same", "same"), ["same", "same"]);
        assert_eq!(marked("", "é über 漢字"), ["", "[é über 漢字]"]);
        assert_eq!(marked(" \n", ""), ["[ \n]", ""]);
    }

    #[test]
    fn space_between_words_does_not_count() {
        let (old, new) = ("One  word\nper line", "One word per line ");
        assert_eq!(marked(old, new), [old, new]);
        // Also before the first of them.
        assert_eq!(marked("  hi there", "hi there"), ["  hi there", "hi there"]);
        assert_eq!(marked("\n(hi)", " (ho)"), ["\n([hi])", " ([ho])"]);
    }

    /// Nothing is made of a text that is too long, and the error says how long it is.
    #[test]
    fn words_of_a_text_that_is_too_long_are_not_counted() {
        let signs = "!".repeat(MAX_DIFF_BYTES + 1);
        let e = words("", &signs).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        assert_eq!(e.detail["side"], "new");
        assert_eq!(e.detail["bytes"], (MAX_DIFF_BYTES + 1).to_string());
        assert_eq!(split_words(&signs, 10), None);

        assert!(words(&"! ".repeat(MAX_DIFF_LINES), "").is_ok());
        let e = words(&"! ".repeat(MAX_DIFF_LINES + 1), "").unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        assert_eq!(e.detail["side"], "old");
    }

    #[test]
    fn refuses_inputs_above_the_limit() {
        let big = "x".repeat(MAX_DIFF_BYTES + 1);
        for (old, new, side) in [(big.as_str(), "", "old"), ("", big.as_str(), "new")] {
            let err = lines(old, new).unwrap_err();
            assert_eq!(err.code, ErrorCode::LimitExceeded);
            assert_eq!(err.detail.get("side").map(String::as_str), Some(side));
        }
        assert!(words(&big, "").is_err() && words("", &"x ".repeat(MAX_DIFF_LINES + 1)).is_err());
        let at_limit = "x".repeat(MAX_DIFF_BYTES);
        assert!(lines(&at_limit, "").is_ok());

        let many = "x\n".repeat(MAX_DIFF_LINES + 1);
        let err = lines("", &many).unwrap_err();
        assert_eq!(err.code, ErrorCode::LimitExceeded);
        assert_eq!(err.detail.get("lines").map(String::as_str), Some("50001"));
        assert!(lines(&"x\n".repeat(MAX_DIFF_LINES), "").is_ok());
    }

    proptest::proptest! {
        /// Kept and deleted lines rebuild the old text, kept and inserted lines the new
        /// one, each numbered 1, 2, 3, … on its side.
        #[test]
        fn rebuilds_both_sides(
            a in proptest::collection::vec("[ab\r]{0,2}", 0..12),
            b in proptest::collection::vec("[ab\r]{0,2}", 0..12),
            crlf in proptest::bool::ANY,
        ) {
            let old = a.join(if crlf { "\r\n" } else { "\n" });
            let new = b.join("\n");
            let got = lines(&old, &new).unwrap();
            let side = |keep: DiffTag, pick: fn(&DiffLine) -> Option<u32>| {
                let kept: Vec<_> = got.iter().filter(|l| l.tag == DiffTag::Equal || l.tag == keep).collect();
                let numbers: Vec<_> = kept.iter().map(|l| pick(l)).collect();
                let texts: Vec<_> = kept.iter().map(|l| l.text.as_str()).collect();
                (texts.join("\n"), numbers)
            };
            let expect_numbers = |n: usize| (1..=n).map(|i| Some(u32::try_from(i).unwrap())).collect::<Vec<_>>();
            let (old_text, old_numbers) = side(DiffTag::Delete, |l| l.old_line);
            let (new_text, new_numbers) = side(DiffTag::Insert, |l| l.new_line);
            proptest::prop_assert_eq!(old_text, split(&old).join("\n"));
            proptest::prop_assert_eq!(new_text, split(&new).join("\n"));
            proptest::prop_assert_eq!(old_numbers, expect_numbers(split(&old).len()));
            proptest::prop_assert_eq!(new_numbers, expect_numbers(split(&new).len()));
        }

        /// The pieces put together are the texts (`marked` checks it), and what is not marked is the
        /// same on both sides but for the space.
        #[test]
        fn words_that_are_not_marked_are_the_same(old in "[ab.é \n]{0,20}", new in "[ab.é \n]{0,20}") {
            marked(&old, &new);
            let words = words(&old, &new).unwrap();
            let same = |pieces: &[DiffPiece]| -> String {
                let same = pieces.iter().filter(|p| !p.differs);
                same.flat_map(|p| p.text.split_whitespace()).collect()
            };
            proptest::prop_assert_eq!(same(&words.old), same(&words.new));
        }
    }

    #[test]
    fn serializes_as_the_ui_expects() {
        let json = serde_json::to_string(&lines("a", "b").unwrap()).unwrap();
        assert_eq!(
            json,
            r#"[{"tag":"delete","old_line":1,"new_line":null,"text":"a"},{"tag":"insert","old_line":null,"new_line":1,"text":"b"}]"#
        );
    }
}
