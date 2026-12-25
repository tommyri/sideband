//! The fields a post can carry next to its text and card: `id`, `topic` and
//! `group`. The format is `docs/plan/notes/groups-and-topics.md`.
//!
//! Templates fill these in and can't check the result, so an empty value is
//! the same as leaving it out, and a line that is too long is shortened. A
//! name that is too long or a field nobody knows is refused, like in a card.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ss_proto::v1::{CardPart, PostGroup};

use crate::{
    cards::{Change, Problem},
    text,
};

/// Longest `id`, for a post, a topic or a group.
const MAX_ID: usize = 100;
const MAX_NAME: usize = 80;
const MAX_LINE: usize = 100;
const MAX_LABEL: usize = 40;
/// Lines a message keeps. The rest are only counted.
const MAX_LINES: usize = 20;
/// Minutes without a new post before a group goes out.
const WAIT: u32 = 10;
const MAX_WAIT: u32 = 30;
const LABEL: &str = "new posts";

/// What members can follow, as its sender names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Topic {
    /// The sender's ID for it, or its name.
    pub key: String,
    pub name: String,
}

/// The group a post belongs to, and the post's own line in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Group {
    /// The sender's ID for it, or its name.
    pub key: String,
    pub name: String,
    pub line: String,
    /// Words after the number of posts.
    pub label: String,
    /// Quiet minutes before it goes out.
    pub wait: u32,
}

/// The three fields of one post.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Extras {
    pub id: Option<String>,
    pub topic: Option<Topic>,
    pub group: Option<Group>,
}

/// Reads the three fields. `content` gives a group's line when it has none.
pub(crate) fn read(
    map: &Map<String, Value>,
    content: &str,
    problems: &mut Vec<Problem>,
    changes: &mut Vec<Change>,
) -> Extras {
    Extras {
        id: id(map.get("id"), "id", problems),
        topic: topic(map.get("topic"), problems),
        group: group(map.get("group"), content, problems, changes),
    }
}

/// Reads `topic`. `None` without one, and after adding a problem.
pub(crate) fn topic(value: Option<&Value>, problems: &mut Vec<Problem>) -> Option<Topic> {
    let map = object(value, "topic", &["name", "id"], problems)?;
    let id = id(map.get("id"), "topic.id", problems);
    let name = label(map.get("name"), "topic.name", MAX_NAME, problems)?;
    Some(Topic {
        key: id.unwrap_or_else(|| name.clone()),
        name,
    })
}

fn group(
    value: Option<&Value>,
    content: &str,
    problems: &mut Vec<Problem>,
    changes: &mut Vec<Change>,
) -> Option<Group> {
    let fields = ["name", "id", "line", "count", "wait"];
    let map = object(value, "group", &fields, problems)?;
    let id = id(map.get("id"), "group.id", problems);
    let label_text = label(map.get("count"), "group.count", MAX_LABEL, problems);
    let wait = wait(map.get("wait"), problems);
    let line = written(map.get("line"), "group.line", problems);
    let name = label(map.get("name"), "group.name", MAX_NAME, problems)?;
    let written_line = line.map(text::one_line).filter(|line| !line.is_empty());
    let shortened = written_line
        .as_deref()
        .is_some_and(|line| line.chars().count() > MAX_LINE);
    if shortened {
        changes.push(Change {
            at: "group.line".to_owned(),
            change: "shortened",
        });
    }
    let line = written_line
        .unwrap_or_else(|| text::one_line(content.trim().lines().next().unwrap_or_default()));
    Some(Group {
        key: id.unwrap_or_else(|| name.clone()),
        name,
        line: shorten(line),
        label: label_text.unwrap_or_else(|| LABEL.to_owned()),
        wait,
    })
}

/// A field that holds other fields. `None` when it is empty.
fn object<'a>(
    value: Option<&'a Value>,
    at: &str,
    fields: &[&str],
    problems: &mut Vec<Problem>,
) -> Option<&'a Map<String, Value>> {
    let value = value.filter(|value| !blank(value))?;
    let Some(map) = value.as_object() else {
        problems.push(Problem::new(
            at,
            r#"must be an object, such as {"name": "The Last Ferry"}"#,
        ));
        return None;
    };
    for name in map.keys().filter(|name| !fields.contains(&name.as_str())) {
        problems.push(Problem::new(
            at,
            format!("unknown field {name:?}. Use {}", fields.join(", ")),
        ));
    }
    Some(map)
}

/// Text that isn't empty. Anything else that is there is a problem.
fn written<'a>(value: Option<&'a Value>, at: &str, problems: &mut Vec<Problem>) -> Option<&'a str> {
    let value = value.filter(|value| !blank(value))?;
    if value.is_string() {
        value.as_str().map(str::trim)
    } else {
        problems.push(Problem::new(at, "must be text"));
        None
    }
}

fn id(value: Option<&Value>, at: &str, problems: &mut Vec<Problem>) -> Option<String> {
    let id = written(value, at, problems)?;
    let count = id.chars().count();
    if count > MAX_ID {
        problems.push(Problem::new(
            at,
            format!("has {count} characters. It can have {MAX_ID}"),
        ));
        return None;
    }
    Some(id.to_owned())
}

/// A name or label: one line, without hidden characters.
fn label(
    value: Option<&Value>,
    at: &str,
    most: usize,
    problems: &mut Vec<Problem>,
) -> Option<String> {
    let written = written(value, at, problems)?;
    text::name(written, most)
        .map_err(|error| {
            let problem = match error {
                text::NameError::Length => format!(
                    "has {} characters. It can have {most}",
                    text::nfc(written).chars().count()
                ),
                text::NameError::Hidden => "must be one line without hidden characters".to_owned(),
            };
            problems.push(Problem::new(at, problem));
        })
        .ok()
}

fn wait(value: Option<&Value>, problems: &mut Vec<Problem>) -> u32 {
    let Some(value) = value.filter(|value| !blank(value)) else {
        return WAIT;
    };
    value
        .as_u64()
        .and_then(|minutes| u32::try_from(minutes).ok())
        .filter(|minutes| (1..=MAX_WAIT).contains(minutes))
        .unwrap_or_else(|| {
            problems.push(Problem::new(
                "group.wait",
                format!("must be a whole number of minutes from 1 to {MAX_WAIT}"),
            ));
            WAIT
        })
}

fn blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(list) => list.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    }
}

fn shorten(line: String) -> String {
    if line.chars().count() <= MAX_LINE {
        return line;
    }
    let kept: String = line.chars().take(MAX_LINE - 1).collect();
    format!("{}…", kept.trim_end())
}

/// What a group's message says about its posts, and its plain text.
/// `newest` is the `content` of the newest post, used when it is the only one.
pub(crate) fn together(
    name: &str,
    label: &str,
    mut lines: Vec<String>,
    newest: String,
) -> (PostGroup, String) {
    lines.sort_by(|a, b| in_order(a, b));
    let count = lines.len();
    lines.truncate(MAX_LINES);
    let content = if count == 1 {
        newest
    } else {
        let mut text = format!("{name}: {count} {label}");
        for line in &lines {
            text.push('\n');
            text.push_str(line);
        }
        if count > lines.len() {
            text.push_str("\n…");
        }
        text
    };
    let group = PostGroup {
        count: u32::try_from(count).unwrap_or(u32::MAX),
        label: label.to_owned(),
        lines,
    };
    (group, content)
}

/// The card of a group whose posts have none.
pub(crate) fn title_card(name: &str) -> Vec<CardPart> {
    vec![CardPart {
        text: Some(name.to_owned()),
        r#as: Some("title".to_owned()),
        ..CardPart::default()
    }]
}

/// Order as people count: `2 · Two` comes before `10 · Ten`.
fn in_order(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (Some(first), Some(second)) = (a.chars().next(), b.chars().next()) else {
            return a.len().cmp(&b.len());
        };
        if first.is_ascii_digit() && second.is_ascii_digit() {
            let (left, rest) = number(a);
            a = rest;
            let (right, rest) = number(b);
            b = rest;
            // Without leading zeros, a longer number is a larger one.
            let order = left.len().cmp(&right.len()).then_with(|| left.cmp(right));
            if order.is_ne() {
                return order;
            }
        } else {
            let order = first.to_lowercase().cmp(second.to_lowercase());
            if order.is_ne() {
                return order;
            }
            a = &a[first.len_utf8()..];
            b = &b[second.len_utf8()..];
        }
    }
}

/// The digits `text` starts with, without leading zeros, and what follows.
fn number(text: &str) -> (&str, &str) {
    let end = text
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(text.len());
    let (digits, rest) = text.split_at(end);
    (digits.trim_start_matches('0'), rest)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn checked(body: &Value) -> Result<(Extras, Vec<Change>), Vec<String>> {
        let (mut problems, mut changes) = (Vec::new(), Vec::new());
        let map = body.as_object().unwrap();
        let extras = read(map, "First line\nsecond", &mut problems, &mut changes);
        if problems.is_empty() {
            Ok((extras, changes))
        } else {
            Err(problems.iter().map(ToString::to_string).collect())
        }
    }

    #[test]
    fn reads_all_three() {
        let (extras, changes) = checked(&json!({
            "id": " episode-8f3a ",
            "topic": {"name": "The Last Ferry", "id": "42"},
            "group": {
                "name": "The Last Ferry · Season 2", "line": "3 · Fog\n signal",
                "count": "new episodes", "wait": 5
            }
        }))
        .unwrap();
        assert_eq!(changes, []);
        assert_eq!(extras.id.as_deref(), Some("episode-8f3a"));
        let topic = extras.topic.unwrap();
        assert_eq!(
            (topic.key.as_str(), topic.name.as_str()),
            ("42", "The Last Ferry")
        );
        let group = extras.group.unwrap();
        assert_eq!(group.key, "The Last Ferry · Season 2");
        assert_eq!(group.line, "3 · Fog signal");
        assert_eq!((group.label.as_str(), group.wait), ("new episodes", 5));
    }

    #[test]
    fn empty_is_left_out() {
        for body in [
            json!({}),
            json!({"id": "", "topic": null, "group": {}}),
            json!({"id": "  ", "topic": {"name": "", "id": ""}, "group": {"name": " ", "id": "7"}}),
        ] {
            assert_eq!(checked(&body).unwrap().0, Extras::default(), "{body}");
        }
        let (extras, _) = checked(&json!({
            "topic": {"name": "News", "id": ""},
            "group": {"name": "Today", "id": null, "line": "", "count": "", "wait": ""}
        }))
        .unwrap();
        assert_eq!(extras.topic.unwrap().key, "News");
        let group = extras.group.unwrap();
        assert_eq!(
            (group.key.as_str(), group.line.as_str()),
            ("Today", "First line")
        );
        assert_eq!((group.label.as_str(), group.wait), ("new posts", 10));
    }

    #[test]
    fn says_what_to_fix() {
        let refused = checked(&json!({
            "id": 7,
            "topic": {"name": "x".repeat(81), "title": "x"},
            "group": {"name": "a\u{202e}b", "count": "c".repeat(41), "wait": 31, "id": "i".repeat(101)}
        }))
        .unwrap_err();
        for expected in [
            "id: must be text",
            "topic: unknown field \"title\". Use name, id",
            "topic.name: has 81 characters. It can have 80",
            "group.id: has 101 characters. It can have 100",
            "group.count: has 41 characters. It can have 40",
            "group.wait: must be a whole number of minutes from 1 to 30",
            "group.name: must be one line without hidden characters",
        ] {
            assert!(
                refused.iter().any(|problem| problem == expected),
                "{expected}: {refused:?}"
            );
        }
        for wait in [json!(0), json!(1.5), json!("10"), json!(-1)] {
            assert!(checked(&json!({"group": {"name": "a", "wait": wait}})).is_err());
        }
        let refused = checked(&json!({"topic": "The Last Ferry"})).unwrap_err();
        assert!(
            refused[0].starts_with("topic: must be an object"),
            "{refused:?}"
        );
    }

    #[test]
    fn a_long_line_is_shortened_and_loses_hidden_characters() {
        let (extras, changes) = checked(&json!({
            "group": {"name": "a", "line": format!("\u{202e}{}", "å".repeat(150))}
        }))
        .unwrap();
        let line = extras.group.unwrap().line;
        assert_eq!(line, format!("{}…", "å".repeat(99)));
        assert_eq!(changes[0].at, "group.line");
    }

    #[test]
    fn lines_are_sorted_as_people_count() {
        let mut lines = vec![
            "10 · J", "2 · B", "1 x 10", "1 x 9", "02 · b", "b", "A", "007", "7a",
        ];
        lines.sort_by(|a, b| in_order(a, b));
        assert_eq!(
            lines,
            [
                "1 x 9", "1 x 10", "2 · B", "02 · b", "007", "7a", "10 · J", "A", "b"
            ]
        );
        // Longer than any integer type.
        let large = "9".repeat(60);
        assert_eq!(in_order("3", &large), Ordering::Less);
        assert_eq!(in_order(&large, &large), Ordering::Equal);
    }

    #[test]
    fn a_group_is_counted_in_full_and_shows_twenty() {
        let lines = |count: usize| (1..=count).rev().map(|n| format!("{n} · E")).collect();
        let (group, content) = together("Show", "new episodes", lines(214), "one".into());
        assert_eq!((group.count, group.lines.len()), (214, 20));
        assert_eq!(group.lines[1], "2 · E");
        assert!(content.starts_with("Show: 214 new episodes\n1 · E\n2 · E\n"));
        assert!(content.ends_with("20 · E\n…"));
        let (group, content) = together("Show", "new episodes", lines(1), "one".into());
        assert_eq!((group.count, content.as_str()), (1, "one"));
    }
}
