//! The checker for cards in bot and webhook posts.
//!
//! [`check`] takes the JSON an author wrote and returns the parts to store
//! and send, or every problem it found. Nothing of the original is kept: an
//! empty part is left out, an unknown part becomes its fallback, an address
//! is rewritten the way a browser reads it, and the longest paragraph is
//! shortened when the card has too much text. A checked card passes again
//! unchanged. The format is `docs/plan/notes/card-format.md`.

mod address;

use serde::Serialize;
use serde_json::{Map, Value};
use ss_proto::v1::CardPart;

/// Longest `content` next to a card, in Unicode scalar values.
pub(crate) const MAX_CONTENT: usize = 2000;
/// Text in one card: every text, label, `alt` and `fallback` together.
const MAX_TEXT: usize = 2000;
const MAX_PARTS: usize = 50;
const MAX_BUTTONS: usize = 5;
const MAX_PICTURES: usize = 4;
const MAX_IN_ROW: usize = 4;
const MAX_LABEL: usize = 40;
/// Problems in one answer, and changes in one answer.
pub(crate) const MAX_PROBLEMS: usize = 10;
const MAX_CHANGES: usize = 50;

const PARTS: &str = "Use text, picture, button, row or column";

/// Something to fix, and where: `card[3].link`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Problem {
    pub at: String,
    pub problem: String,
}

impl Problem {
    pub fn new(at: impl Into<String>, problem: impl Into<String>) -> Self {
        Self {
            at: at.into(),
            problem: problem.into(),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.at, self.problem)
    }
}

/// Something the server changed in a card it accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Change {
    pub at: String,
    pub change: &'static str,
}

/// A card that may be stored and sent. `parts` is empty when every part was.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Checked {
    pub parts: Vec<CardPart>,
    pub changes: Vec<Change>,
}

/// Whether a post's `card` field holds nothing at all.
pub(crate) fn absent(card: Option<&Value>) -> bool {
    card.is_none_or(|card| card.is_null() || card.as_array().is_some_and(Vec::is_empty))
}

/// Checks `card` and the `content` next to it.
pub(crate) fn check(content: &str, card: &Value) -> Result<Checked, Vec<Problem>> {
    let mut checker = Checker::default();
    match content.trim().chars().count() {
        0 => checker.say("content", "is required next to a card"),
        count if count > MAX_CONTENT => checker.say("content", too_long(count)),
        _ => {}
    }
    checker.card(card)
}

/// [`check`] for a card that arrived as protobuf.
pub(crate) fn check_parts(content: &str, card: &[CardPart]) -> Result<Checked, Vec<Problem>> {
    let value = serde_json::to_value(card)
        .map_err(|_| vec![Problem::new("card", "can't be read as a card")])?;
    check(content, &value)
}

/// The problem with a `content` of `count` characters.
pub(crate) fn too_long(count: usize) -> String {
    format!("has {count} characters. It can have {MAX_CONTENT}")
}

/// Address of the picture at `index`, counting the card's pictures from 0 in
/// reading order.
pub(crate) fn picture(card: &[CardPart], index: usize) -> Option<&str> {
    fn walk<'a>(parts: &'a [CardPart], out: &mut Vec<&'a str>) {
        for part in parts {
            out.extend(part.picture.as_deref());
            walk(&part.row, out);
            walk(&part.column, out);
        }
    }
    let mut found = Vec::new();
    walk(card, &mut found);
    found.get(index).copied()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Card,
    Row,
    Column,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Picture,
    Button,
    Row,
    Column,
}

impl Kind {
    const ALL: [Self; 5] = [
        Self::Text,
        Self::Picture,
        Self::Button,
        Self::Row,
        Self::Column,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Picture => "picture",
            Self::Button => "button",
            Self::Row => "row",
            Self::Column => "column",
        }
    }

    const fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Text => &["as"],
            Self::Picture => &["alt", "as"],
            Self::Button => &["link"],
            Self::Row | Self::Column => &[],
        }
    }

    const fn styles(self) -> &'static [&'static str] {
        match self {
            Self::Text => &["title", "note", "strong"],
            Self::Picture => &["poster"],
            Self::Button | Self::Row | Self::Column => &[],
        }
    }
}

/// A kept part, with where it was in the original.
struct Node {
    at: String,
    /// Its own fields. `row` and `column` are filled from `kids` at the end.
    part: CardPart,
    kind: Kind,
    kids: Vec<Self>,
}

impl Node {
    fn paragraph(at: &str, text: &str) -> Self {
        Self::new(
            at,
            Kind::Text,
            CardPart {
                text: Some(text.to_owned()),
                ..CardPart::default()
            },
        )
    }

    fn new(at: &str, kind: Kind, part: CardPart) -> Self {
        Self {
            at: at.to_owned(),
            part,
            kind,
            kids: Vec::new(),
        }
    }

    fn characters(&self) -> usize {
        let part = &self.part;
        [&part.text, &part.button, &part.alt, &part.fallback]
            .into_iter()
            .flatten()
            .map(|text| text.chars().count())
            .chain(self.kids.iter().map(Self::characters))
            .sum()
    }

    fn count(&self, matches: fn(Kind) -> bool) -> usize {
        usize::from(matches(self.kind))
            + self
                .kids
                .iter()
                .map(|kid| kid.count(matches))
                .sum::<usize>()
    }

    fn into_part(self) -> CardPart {
        let mut part = self.part;
        let kids = self.kids.into_iter().map(Self::into_part).collect();
        match self.kind {
            Kind::Row => part.row = kids,
            Kind::Column => part.column = kids,
            Kind::Text | Kind::Picture | Kind::Button => {}
        }
        part
    }
}

enum Outcome {
    Kept(Box<Node>),
    /// Nothing to show, so nothing to count.
    Empty,
    /// A problem was reported.
    Refused,
}

#[derive(Default)]
struct Checker {
    problems: Vec<Problem>,
    changes: Vec<Change>,
}

impl Checker {
    fn say(&mut self, at: impl Into<String>, problem: impl Into<String>) {
        if self.problems.len() < MAX_PROBLEMS {
            self.problems.push(Problem::new(at, problem));
        }
    }

    fn changed(&mut self, at: &str, change: &'static str) {
        if self.changes.len() < MAX_CHANGES {
            self.changes.push(Change {
                at: at.to_owned(),
                change,
            });
        }
    }

    fn card(mut self, card: &Value) -> Result<Checked, Vec<Problem>> {
        let (mut nodes, _) = self.items(card, "card", Place::Card);
        for (count, most, what) in [
            (total(&nodes, |_| true), MAX_PARTS, "parts"),
            (
                total(&nodes, |kind| kind == Kind::Button),
                MAX_BUTTONS,
                "buttons",
            ),
            (
                total(&nodes, |kind| kind == Kind::Picture),
                MAX_PICTURES,
                "pictures",
            ),
        ] {
            if count > most {
                self.say(
                    "card",
                    format!("has {count} {what}. A card can have {most}"),
                );
            }
        }
        // Only a card that is otherwise right is worth shortening, and it has
        // few enough parts to search again after each cut.
        if self.problems.is_empty() {
            self.shorten(&mut nodes);
        }
        if self.problems.is_empty() {
            Ok(Checked {
                parts: nodes.into_iter().map(Node::into_part).collect(),
                changes: self.changes,
            })
        } else {
            Err(self.problems)
        }
    }

    /// The kept parts of a list, and how many it has, refused ones included.
    fn items(&mut self, value: &Value, at: &str, place: Place) -> (Vec<Node>, usize) {
        if blank(value) {
            return (Vec::new(), 0);
        }
        let Some(list) = value.as_array() else {
            self.say(at, "must be a list");
            return (Vec::new(), 1);
        };
        let mut kept = Vec::new();
        let mut count = 0;
        for (index, item) in list.iter().enumerate() {
            // Enough to answer with. Don't read the rest of a long list.
            if self.problems.len() == MAX_PROBLEMS {
                break;
            }
            let at = format!("{at}[{index}]");
            match self.part(item, &at, place) {
                Outcome::Kept(node) => {
                    kept.push(*node);
                    count += 1;
                }
                Outcome::Refused => count += 1,
                Outcome::Empty => self.changed(&at, "left out, empty"),
            }
        }
        (kept, count)
    }

    fn part(&mut self, value: &Value, at: &str, place: Place) -> Outcome {
        let Some(map) = value.as_object() else {
            self.say(at, r#"must be a part, such as {"text": "Hello"}"#);
            return Outcome::Refused;
        };
        let fallback = match map.get("fallback") {
            Some(value) if !blank(value) => {
                let Some(text) = value.as_str() else {
                    self.say(format!("{at}.fallback"), "must be text");
                    return Outcome::Refused;
                };
                Some(text)
            }
            _ => None,
        };
        let kinds: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|kind| map.contains_key(kind.name()))
            .collect();
        let kind = kinds.first().copied();
        let unknown: Vec<&str> = map
            .keys()
            .map(String::as_str)
            .filter(|key| {
                *key != "fallback"
                    && !Kind::ALL.iter().any(|kind| kind.name() == *key)
                    && kind.is_none_or(|kind| !kind.fields().contains(key))
            })
            .collect();
        let newer = kind.is_none_or(|kind| !unknown.is_empty() || unknown_style(kind, map));
        if let Some(fallback) = fallback
            && kinds.len() < 2
            && newer
        {
            self.changed(at, "replaced by its fallback");
            return Outcome::Kept(Box::new(Node::paragraph(at, fallback)));
        }
        let Some(kind) = kind else {
            let problem = unknown
                .first()
                .map_or_else(|| format!("is empty. {PARTS}"), |name| unknown_part(name));
            self.say(at, problem);
            return Outcome::Refused;
        };
        if let [first, second, ..] = kinds.as_slice() {
            self.say(
                at,
                format!(
                    "is both {} and {}. Split it into two parts",
                    first.name(),
                    second.name()
                ),
            );
            return Outcome::Refused;
        }
        for name in &unknown {
            self.say(at, unknown_field(kind, name));
        }
        let mut outcome = self.known(kind, map, at, place);
        if let Outcome::Kept(node) = &mut outcome {
            node.part.fallback = fallback.map(ToOwned::to_owned);
        }
        if unknown.is_empty() {
            outcome
        } else {
            Outcome::Refused
        }
    }

    fn known(&mut self, kind: Kind, map: &Map<String, Value>, at: &str, place: Place) -> Outcome {
        let value = map.get(kind.name()).unwrap_or(&Value::Null);
        match kind {
            Kind::Row | Kind::Column => self.group(kind, value, at, place),
            _ if blank(value) => Outcome::Empty,
            Kind::Button if map.get("link").is_some_and(blank) => Outcome::Empty,
            _ => {
                let Some(text) = value.as_str() else {
                    self.say(format!("{at}.{}", kind.name()), "must be text");
                    return Outcome::Refused;
                };
                let before = self.problems.len();
                let part = match kind {
                    Kind::Picture => self.picture(text, map, at, place),
                    Kind::Button => self.button(text, map, at),
                    _ => CardPart {
                        text: Some(text.to_owned()),
                        r#as: self.style(kind, map, at),
                        ..CardPart::default()
                    },
                };
                if self.problems.len() > before {
                    Outcome::Refused
                } else {
                    Outcome::Kept(Box::new(Node::new(at, kind, part)))
                }
            }
        }
    }

    fn group(&mut self, kind: Kind, value: &Value, at: &str, place: Place) -> Outcome {
        let problem = match (kind, place) {
            (Kind::Row, Place::Card) | (Kind::Column, Place::Row) => None,
            (Kind::Column, Place::Card) => Some("a column must be inside a row"),
            (Kind::Row, Place::Row) => Some("a row can't be inside a row"),
            (Kind::Row, _) => Some("a row can't be inside a column"),
            _ => Some("a column can't be inside a column"),
        };
        if let Some(problem) = problem {
            self.say(at, problem);
            return Outcome::Refused;
        }
        let inside = if kind == Kind::Row {
            Place::Row
        } else {
            Place::Column
        };
        let list = format!("{at}.{}", kind.name());
        let (kids, count) = self.items(value, &list, inside);
        if kind == Kind::Row && count > MAX_IN_ROW {
            self.say(
                list,
                format!("has {count} parts. A row can have {MAX_IN_ROW}"),
            );
            return Outcome::Refused;
        }
        if kids.is_empty() {
            return if count == 0 {
                Outcome::Empty
            } else {
                Outcome::Refused
            };
        }
        let mut node = Node::new(at, kind, CardPart::default());
        node.kids = kids;
        Outcome::Kept(Box::new(node))
    }

    fn picture(
        &mut self,
        address: &str,
        map: &Map<String, Value>,
        at: &str,
        place: Place,
    ) -> CardPart {
        let picture = match address::picture(address) {
            Ok(picture) => Some(picture),
            Err(problem) => {
                self.say(format!("{at}.picture"), problem);
                None
            }
        };
        let style = self.style(Kind::Picture, map, at);
        if style.is_some() && place == Place::Card {
            self.say(format!("{at}.as"), "a poster must be inside a row");
        }
        let alt = map
            .get("alt")
            .and_then(Value::as_str)
            .filter(|alt| !alt.trim().is_empty());
        if alt.is_none() {
            self.say(
                format!("{at}.alt"),
                "is required. Say what the picture shows",
            );
        }
        CardPart {
            picture,
            alt: alt.map(ToOwned::to_owned),
            r#as: style,
            ..CardPart::default()
        }
    }

    fn button(&mut self, label: &str, map: &Map<String, Value>, at: &str) -> CardPart {
        let button = match crate::text::name(label, MAX_LABEL) {
            Ok(label) => Some(label),
            Err(error) => {
                let problem = match error {
                    crate::text::NameError::Length => format!(
                        "has {} characters. A label can have {MAX_LABEL}",
                        crate::text::nfc(label.trim()).chars().count()
                    ),
                    crate::text::NameError::Hidden => {
                        "must be one line without hidden characters".to_owned()
                    }
                };
                self.say(format!("{at}.button"), problem);
                None
            }
        };
        let link = match map.get("link") {
            None => Err("is required".to_owned()),
            Some(Value::String(link)) => address::link(link),
            Some(_) => Err("must be text".to_owned()),
        };
        let link = link
            .map_err(|problem| self.say(format!("{at}.link"), problem))
            .ok();
        CardPart {
            button,
            link,
            ..CardPart::default()
        }
    }

    /// The part's `as`, when it has one.
    fn style(&mut self, kind: Kind, map: &Map<String, Value>, at: &str) -> Option<String> {
        let value = map.get("as").filter(|value| !blank(value))?;
        let style = value.as_str().filter(|as_| kind.styles().contains(as_));
        if style.is_none() {
            self.say(
                format!("{at}.as"),
                if kind == Kind::Picture {
                    "must be poster. Leave it out for a square"
                } else {
                    "must be title, note or strong. Leave it out for a paragraph"
                },
            );
        }
        style.map(ToOwned::to_owned)
    }

    /// Cuts the longest paragraph, then the next, until the text fits.
    fn shorten(&mut self, nodes: &mut [Node]) {
        let mut characters: usize = nodes.iter().map(Node::characters).sum();
        while characters > MAX_TEXT {
            let mut longest: Option<(&mut Node, usize)> = None;
            for node in paragraphs(nodes) {
                let length = node.part.text.as_deref().map_or(0, |t| t.chars().count());
                if length > longest.as_ref().map_or(1, |(_, most)| *most) {
                    longest = Some((node, length));
                }
            }
            let Some((node, length)) = longest else {
                self.say(
                    "card",
                    format!(
                        "has {characters} characters. A card can have {MAX_TEXT}, and only paragraphs are shortened"
                    ),
                );
                return;
            };
            let keep = length.saturating_sub(characters - MAX_TEXT).max(1);
            let text = node.part.text.take().unwrap_or_default();
            let start: String = text.chars().take(keep - 1).collect();
            let cut = format!("{}…", start.trim_end());
            characters -= length - cut.chars().count();
            node.part.text = Some(cut);
            let at = node.at.clone();
            self.changed(&at, "shortened");
        }
    }
}

fn total(nodes: &[Node], matches: fn(Kind) -> bool) -> usize {
    nodes.iter().map(|node| node.count(matches)).sum()
}

/// Every text without an `as`, in reading order.
fn paragraphs(nodes: &mut [Node]) -> Vec<&mut Node> {
    let mut found = Vec::new();
    for node in nodes {
        if node.kind == Kind::Text && node.part.r#as.is_none() {
            found.push(node);
        } else {
            found.extend(paragraphs(&mut node.kids));
        }
    }
    found
}

/// What a template leaves behind when it had nothing to fill in.
fn blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        _ => false,
    }
}

fn unknown_style(kind: Kind, map: &Map<String, Value>) -> bool {
    !kind.styles().is_empty()
        && map.get("as").is_some_and(|value| {
            !blank(value)
                && value
                    .as_str()
                    .is_none_or(|as_| !kind.styles().contains(&as_))
        })
}

fn unknown_part(name: &str) -> String {
    let hint = match name {
        "title" | "heading" | "header" => r#"Use {"text": "…", "as": "title"}"#,
        "description" | "body" | "content" | "paragraph" => "Use text",
        "image" | "img" | "photo" | "thumbnail" => "Use picture",
        "link" | "url" => r#"Use {"button": "…", "link": "…"}"#,
        "type" => r#"The part's name is the key, as in {"text": "Hello"}"#,
        _ => PARTS,
    };
    format!(
        r#"unknown part "{}". {hint}, or add "fallback""#,
        clip(name)
    )
}

fn unknown_field(kind: Kind, name: &str) -> String {
    let hint = match (kind, name) {
        (Kind::Button, "url" | "href" | "to") => r#"Use "link""#,
        (Kind::Picture, "description" | "says" | "title") => r#"Use "alt""#,
        (Kind::Text, "style" | "size" | "weight") => r#"Use "as""#,
        (_, "type") => "The part's name is enough",
        (Kind::Text, _) => r#"It can have "as""#,
        (Kind::Picture, _) => r#"It can have "alt" and "as""#,
        (Kind::Button, _) => r#"It can have "link""#,
        (Kind::Row | Kind::Column, _) => "It has no other fields",
    };
    format!(
        r#"unknown field "{}" on a {}. {hint}"#,
        clip(name),
        kind.name()
    )
}

/// Enough of a name to recognise it in an error.
fn clip(name: &str) -> String {
    const MOST: usize = 40;
    if name.chars().count() > MOST {
        format!("{}…", name.chars().take(MOST - 1).collect::<String>())
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests;
