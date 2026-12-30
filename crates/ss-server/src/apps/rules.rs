//! What an app says about its data: the plain part of its file.
//!
//! The server never runs an app. It reads these rules, checks them when the
//! app is installed, and trusts nothing else
//! (`docs/plan/notes/app-data.md`). A part this version doesn't know is
//! refused, so an app never believes in a rule that nobody keeps.

use std::collections::BTreeMap;

use jiff::civil::Weekday;
use serde_json::{Map, Value};

use super::{
    item, may_point,
    rounds::{self, Rounds},
};

/// Longest rules, in bytes.
pub(crate) const MAX_RULES: usize = 64 * 1024;
const MAX_LISTS: usize = 20;
const MAX_FIELDS: usize = 20;
const MAX_EACH: u64 = 1000;
const MAX_LABEL: usize = 100;
/// Characters in what an app posts.
const MAX_SAYS: usize = 200;
const MAX_CHOICES: usize = 50;
/// In the message about a part this version doesn't have. A newer one may.
pub(super) const UNKNOWN_PART: &str = "isn't known here.";
/// Rows in one field.
pub(crate) const MAX_ROWS: usize = 50;
/// Names the view gives something else.
const RESERVED: [&str; 11] = [
    "where", "me", "manager", "round", "screen", "back", "id", "by", "at", "changed", "row",
];

/// An app's rules.
#[derive(Debug, Clone)]
pub(crate) struct Rules {
    pub name: String,
    pub round: Option<Rounds>,
    pub lists: BTreeMap<String, List>,
    pub chat: Option<Chat>,
    pub post: Option<Post>,
}

/// One message for each round, when it is done.
#[derive(Debug, Clone)]
pub(crate) struct Post {
    pub says: String,
    /// The list that members take part in.
    pub about: String,
}

/// The chat beside the app, one for each round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chat {
    pub name: String,
    /// The list whose seal it follows.
    pub follows: String,
}

#[derive(Debug, Clone)]
pub(crate) struct List {
    pub fields: Fields,
    pub see: See,
    pub add: By,
    /// Who may change each field. One that isn't here never changes.
    pub change: BTreeMap<String, By>,
    /// Who may remove an entry, besides managers. `None` is nobody at all.
    pub remove: Option<By>,
    /// Entries one member may have: in a round, or in all.
    pub each: u64,
    /// A field where a member uses each value once.
    pub once: Option<String>,
    /// Whether each round has its own entries.
    pub rounds: bool,
    pub shows: Shows,
}

pub(crate) type Fields = BTreeMap<String, Field>;

/// Who sees an entry somebody else added.
/// The later ones hide more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum See {
    Everyone,
    /// Those who have added theirs, until the round closes.
    Added,
    /// Nobody, until the round closes.
    Closed,
    Owner,
}

impl See {
    pub fn sealed(self) -> bool {
        matches!(self, Self::Added | Self::Closed)
    }
}

/// Who may do something to an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum By {
    /// Everyone who may use the app.
    Anyone,
    /// The member who added it.
    Owner,
    Manager,
}

/// What a list tells about entries it hides. The later ones tell more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Shows {
    Nothing,
    Count,
    Who,
}

#[derive(Debug, Clone)]
pub(crate) struct Field {
    pub label: String,
    pub kind: Kind,
    pub optional: bool,
    pub starts: Option<Value>,
}

#[derive(Debug, Clone)]
pub(crate) enum Kind {
    Text {
        max: usize,
        lines: bool,
    },
    Number {
        min: Option<f64>,
        max: Option<f64>,
        decimals: usize,
    },
    Yes,
    Pick(Vec<String>),
    Day,
    Person,
    /// An entry in the named list.
    Entry(String),
    Rows {
        of: Fields,
        count: Option<usize>,
        once: Option<String>,
    },
}

/// A mistake in the rules: where, and what to do.
type Checked<T> = Result<T, String>;

/// Reads and checks an app's rules. The error is for the app's author.
pub(crate) fn parse(text: &str) -> Checked<Rules> {
    if text.len() > MAX_RULES {
        return Err("the rules are longer than 64 KB".into());
    }
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("the rules aren't JSON: {error}"))?;
    let app = Part::new("app", &value)?;
    app.only(&["format", "name", "round", "data", "chat", "post"])?;
    if app.map.get("format").and_then(Value::as_u64) != Some(1) {
        return Err("app.format: must be 1".into());
    }
    let name = app.label("name")?;
    let round = app.part("round")?.map(|part| round(&part)).transpose()?;
    let mut lists = BTreeMap::new();
    if let Some(data) = app.part("data")? {
        if data.map.len() > MAX_LISTS {
            return Err(format!("app.data: at most {MAX_LISTS} lists"));
        }
        for name in data.map.keys() {
            data.named(name)?;
            let part = data.required(name)?;
            lists.insert(name.clone(), list(&part, round.is_some())?);
        }
    }
    let chat = app
        .part("chat")?
        .map(|part| chat(&part, &lists))
        .transpose()?;
    let post = app
        .part("post")?
        .map(|part| post(&part, &lists))
        .transpose()?;
    let rules = Rules {
        name,
        round,
        lists,
        chat,
        post,
    };
    rules.pointers()?;
    Ok(rules)
}

impl Rules {
    /// Every `entry` field names a list that exists, and can't tell about
    /// something that list hides. A list that goes on may point into a sealed
    /// one: there it is checked that the round has closed.
    fn pointers(&self) -> Checked<()> {
        for (name, list) in &self.lists {
            for (field, target) in list.fields.iter().flat_map(|(name, field)| {
                let inner = match &field.kind {
                    Kind::Rows { of, .. } => of.values().collect(),
                    _ => vec![field],
                };
                inner
                    .into_iter()
                    .filter_map(move |field| match &field.kind {
                        Kind::Entry(target) => Some((name, target)),
                        _ => None,
                    })
            }) {
                if !self.lists.contains_key(target) {
                    return Err(format!(
                        "app.data.{name}.list.{field}: there is no list called {target}"
                    ));
                }
                let to = &self.lists[target];
                let later = !list.rounds && to.see.sealed();
                if !later && !may_point(list.see, to.see, name == target) {
                    return Err(format!(
                        "app.data.{name}.list.{field}: more people see {name} than {target}, so \
                         it would tell them what {target} hides. Use the same see in both, or \
                         let {name} last always"
                    ));
                }
            }
        }
        Ok(())
    }
}

fn round(part: &Part<'_>) -> Checked<Rounds> {
    part.only(&["every", "on", "at", "in"])?;
    let weekday = match part.one_of("every", &["day", "week"])? {
        Some("day") => {
            if part.map.contains_key("on") {
                return Err(part.wrong("on", "is only for every: \"week\""));
            }
            None
        }
        Some(_) => Some(match part.one_of("on", &WEEK)? {
            Some("monday") => Weekday::Monday,
            Some("tuesday") => Weekday::Tuesday,
            Some("wednesday") => Weekday::Wednesday,
            Some("thursday") => Weekday::Thursday,
            Some("friday") => Weekday::Friday,
            Some("saturday") => Weekday::Saturday,
            Some(_) => Weekday::Sunday,
            None => return Err(part.wrong("on", "is required, such as \"monday\"")),
        }),
        None => return Err(part.wrong("every", "is required: \"day\" or \"week\"")),
    };
    let at = part
        .text("at")?
        .filter(|at| at.len() == 5 && at.as_bytes()[2] == b':')
        .and_then(|at| at.parse().ok())
        .ok_or_else(|| part.wrong("at", "is required, such as \"18:00\""))?;
    let zone = part
        .text("in")?
        .and_then(rounds::zone)
        .ok_or_else(|| part.wrong("in", "must be a time zone, such as \"Europe/Oslo\""))?;
    Ok(Rounds { weekday, at, zone })
}

fn chat(part: &Part<'_>, lists: &BTreeMap<String, List>) -> Checked<Chat> {
    part.only(&["name", "follows"])?;
    Ok(Chat {
        name: part.label("name")?,
        follows: shared(part, "follows", lists)?,
    })
}

fn post(part: &Part<'_>, lists: &BTreeMap<String, List>) -> Checked<Post> {
    part.only(&["says", "about"])?;
    let says = part.text("says")?.unwrap_or_default();
    Ok(Post {
        says: crate::text::name(says, MAX_SAYS)
            .map_err(|_| part.wrong("says", "must be one line of 1 to 200 characters"))?,
        about: shared(part, "about", lists)?,
    })
}

/// The list that `name` names. It lasts for a round, and members see what
/// the others added at some time.
fn shared(part: &Part<'_>, name: &str, lists: &BTreeMap<String, List>) -> Checked<String> {
    let list = part
        .text(name)?
        .ok_or_else(|| part.wrong(name, "is required: the name of a list"))?;
    match lists.get(list) {
        None => Err(part.wrong(name, "isn't a list in this app")),
        Some(list) if !list.rounds => {
            Err(part.wrong(name, "must be a list that lasts for a round"))
        }
        Some(list) if list.see == See::Owner => {
            Err(part.wrong(name, "can't be a list that only its owners see"))
        }
        Some(_) => Ok(list.to_owned()),
    }
}

const WEEK: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

fn list(part: &Part<'_>, has_rounds: bool) -> Checked<List> {
    part.only(&[
        "list", "see", "add", "change", "remove", "each", "once", "lasts", "one", "shows",
    ])?;
    let fields = fields(&part.required("list")?, true)?;
    let see = match part.one_of("see", &["everyone", "owner", "added", "closed"])? {
        Some("everyone") => See::Everyone,
        Some("owner") => See::Owner,
        Some("added") => See::Added,
        Some(_) => See::Closed,
        None => {
            return Err(part.wrong("see", "is required: everyone, owner, added or closed"));
        }
    };
    let rounds = match part.one_of("lasts", &["round", "always"])? {
        Some("round") if !has_rounds => {
            return Err(part.wrong("lasts", "can't be \"round\" in an app without rounds"));
        }
        Some(lasts) => lasts == "round",
        None => has_rounds,
    };
    if see.sealed() && !rounds {
        return Err(part.wrong("see", "added and closed need a list that lasts for a round"));
    }
    let each = part.whole("each", 1, MAX_EACH)?;
    // Otherwise someone adds nonsense, reads everything, and adds their real
    // ones without a mark.
    if see == See::Added && each != Some(1) {
        return Err(part.wrong("each", "must be 1 with see: \"added\""));
    }
    let remove = match part.one_of("remove", &["owner", "anyone", "manager", "nobody"])? {
        Some(_) if see.sealed() => {
            return Err(part.wrong("remove", "isn't possible in a sealed list"));
        }
        None if see.sealed() => None,
        Some("nobody") => None,
        Some(who) => by(who),
        None => Some(By::Owner),
    };
    let once = part.field_of("once", &fields)?;
    part.label_if("one")?;
    Ok(List {
        see,
        add: match part.one_of("add", &["anyone", "manager"])? {
            Some("manager") => By::Manager,
            _ => By::Anyone,
        },
        change: change(part, &fields)?,
        remove,
        each: each.unwrap_or(100),
        once,
        rounds,
        shows: match part.one_of("shows", &["count", "who"])? {
            Some("count") => Shows::Count,
            Some(_) => Shows::Who,
            None => Shows::Nothing,
        },
        fields,
    })
}

const CHANGERS: [&str; 3] = ["owner", "anyone", "manager"];

fn by(who: &str) -> Option<By> {
    match who {
        "owner" => Some(By::Owner),
        "anyone" => Some(By::Anyone),
        "manager" => Some(By::Manager),
        _ => None,
    }
}

fn change(part: &Part<'_>, fields: &Fields) -> Checked<BTreeMap<String, By>> {
    if let Some(Value::Object(_)) = part.map.get("change") {
        let each = part.required("change")?;
        let mut change = BTreeMap::new();
        for field in each.map.keys() {
            if !fields.contains_key(field) {
                return Err(each.wrong(field, "isn't a field in this list"));
            }
            if let Some(who) = each.one_of(field, &CHANGERS)?.and_then(by) {
                change.insert(field.clone(), who);
            }
        }
        return Ok(change);
    }
    let who = part.one_of("change", &CHANGERS)?.and_then(by);
    Ok(who.map_or_else(BTreeMap::new, |who| {
        fields.keys().map(|field| (field.clone(), who)).collect()
    }))
}

fn fields(part: &Part<'_>, rows: bool) -> Checked<Fields> {
    if part.map.is_empty() || part.map.len() > MAX_FIELDS {
        return Err(format!("{}: needs 1 to {MAX_FIELDS} fields", part.at));
    }
    part.map
        .keys()
        .map(|name| {
            part.named(name)?;
            Ok((name.clone(), field(&part.required(name)?, rows)?))
        })
        .collect()
}

const KINDS: [(&str, &[&str]); 8] = [
    ("text", &["max", "lines"]),
    ("number", &["min", "max", "decimals"]),
    ("yes", &[]),
    ("pick", &["choices"]),
    ("day", &[]),
    ("person", &[]),
    ("entry", &["list"]),
    ("rows", &["of", "count", "one", "once"]),
];

fn field(part: &Part<'_>, rows: bool) -> Checked<Field> {
    let kinds: Vec<_> = KINDS
        .iter()
        .filter(|(kind, _)| part.map.contains_key(*kind))
        .collect();
    let [(name, options)] = kinds[..] else {
        return Err(format!(
            "{}: needs one kind: text, number, yes, pick, day, person, entry or rows",
            part.at
        ));
    };
    let mut known = vec![*name, "optional", "starts"];
    known.extend_from_slice(options);
    part.only(&known)?;
    let label = part.label(name)?;
    let kind = match *name {
        "text" => Kind::Text {
            max: usize::try_from(part.whole("max", 1, 2000)?.unwrap_or(200)).unwrap_or(200),
            lines: part.yes("lines")?,
        },
        "number" => {
            let (min, max) = (part.number("min")?, part.number("max")?);
            if min.zip(max).is_some_and(|(min, max)| min > max) {
                return Err(part.wrong("min", "is more than max"));
            }
            Kind::Number {
                min,
                max,
                decimals: usize::try_from(part.whole("decimals", 0, 3)?.unwrap_or(0)).unwrap_or(0),
            }
        }
        "yes" => Kind::Yes,
        "pick" => Kind::Pick(choices(part)?),
        "day" => Kind::Day,
        "person" => Kind::Person,
        "entry" => Kind::Entry(
            part.text("list")?
                .ok_or_else(|| part.wrong("list", "is required: the list it points into"))?
                .to_owned(),
        ),
        _ if !rows => return Err(format!("{}: rows can't have rows of their own", part.at)),
        _ => {
            let of = fields(&part.required("of")?, false)?;
            part.label_if("one")?;
            Kind::Rows {
                count: part
                    .whole("count", 1, MAX_ROWS as u64)?
                    .and_then(|count| usize::try_from(count).ok()),
                once: part.field_of("once", &of)?,
                of,
            }
        }
    };
    let mut field = Field {
        label,
        kind,
        optional: part.yes("optional")?,
        starts: None,
    };
    if let Some(starts) = part.map.get("starts") {
        if matches!(
            field.kind,
            Kind::Person | Kind::Entry(_) | Kind::Rows { .. }
        ) {
            return Err(part.wrong("starts", "isn't possible for this kind of field"));
        }
        let starts = item::clean(&field, Some(starts.clone()))
            .map_err(|error| part.wrong("starts", &error))?;
        field.starts = (!starts.is_null()).then_some(starts);
    }
    Ok(field)
}

fn choices(part: &Part<'_>) -> Checked<Vec<String>> {
    let wrong = || part.wrong("choices", "must be a list of 1 to 50 different texts");
    let Some(Value::Array(values)) = part.map.get("choices") else {
        return Err(wrong());
    };
    let mut choices: Vec<String> = Vec::new();
    for value in values {
        let choice = value.as_str().ok_or_else(wrong)?;
        if choice.trim() != choice
            || choice.is_empty()
            || choice.chars().count() > MAX_LABEL
            || choices.iter().any(|other| other == choice)
        {
            return Err(wrong());
        }
        choices.push(choice.to_owned());
    }
    if choices.is_empty() || choices.len() > MAX_CHOICES {
        return Err(wrong());
    }
    Ok(choices)
}

/// One object in the rules, and where it stands.
struct Part<'a> {
    at: String,
    map: &'a Map<String, Value>,
}

impl<'a> Part<'a> {
    fn new(at: impl Into<String>, value: &'a Value) -> Checked<Self> {
        let at = at.into();
        match value {
            Value::Object(map) => Ok(Self { at, map }),
            _ => Err(format!("{at}: must be an object")),
        }
    }

    fn wrong(&self, name: &str, what: &str) -> String {
        format!("{}.{name}: {what}", self.at)
    }

    fn only(&self, known: &[&str]) -> Checked<()> {
        match self.map.keys().find(|name| !known.contains(&name.as_str())) {
            Some(name) => {
                Err(self.wrong(name, &format!("{UNKNOWN_PART} Use {}", known.join(", "))))
            }
            None => Ok(()),
        }
    }

    fn part(&self, name: &str) -> Checked<Option<Self>> {
        self.map
            .get(name)
            .map(|value| Part::new(format!("{}.{name}", self.at), value))
            .transpose()
    }

    fn required(&self, name: &str) -> Checked<Self> {
        self.part(name)?
            .ok_or_else(|| self.wrong(name, "is required"))
    }

    /// Checks a name the author chose.
    fn named(&self, name: &str) -> Checked<()> {
        let mut chars = name.chars();
        if name.len() <= 40
            && chars.next().is_some_and(|first| first.is_ascii_lowercase())
            && chars.all(|char| char.is_ascii_alphanumeric())
            && !RESERVED.contains(&name)
        {
            return Ok(());
        }
        Err(self.wrong(
            name,
            "isn't a name you can use. Start with a small letter, then letters and digits",
        ))
    }

    fn text(&self, name: &str) -> Checked<Option<&'a str>> {
        match self.map.get(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(self.wrong(name, "must be a text")),
        }
    }

    fn label_if(&self, name: &str) -> Checked<Option<String>> {
        self.text(name)?
            .map(|text| {
                crate::text::name(text, MAX_LABEL)
                    .map_err(|_| self.wrong(name, "must be a text of 1 to 100 characters"))
            })
            .transpose()
    }

    fn label(&self, name: &str) -> Checked<String> {
        self.label_if(name)?
            .ok_or_else(|| self.wrong(name, "is required"))
    }

    fn one_of(&self, name: &str, choices: &[&str]) -> Checked<Option<&'a str>> {
        let text = self.text(name)?;
        if text.is_some_and(|text| !choices.contains(&text)) {
            return Err(self.wrong(name, &format!("must be one of {}", choices.join(", "))));
        }
        Ok(text)
    }

    fn field_of(&self, name: &str, fields: &Fields) -> Checked<Option<String>> {
        let field = self.text(name)?;
        if field.is_some_and(|field| !fields.contains_key(field)) {
            return Err(self.wrong(name, "must be one of the fields"));
        }
        Ok(field.map(str::to_owned))
    }

    fn yes(&self, name: &str) -> Checked<bool> {
        match self.map.get(name) {
            None => Ok(false),
            Some(Value::Bool(yes)) => Ok(*yes),
            Some(_) => Err(self.wrong(name, "must be true or false")),
        }
    }

    fn number(&self, name: &str) -> Checked<Option<f64>> {
        match self.map.get(name) {
            None => Ok(None),
            Some(value) => value
                .as_f64()
                .filter(|number| number.abs() <= item::MAX_NUMBER)
                .map(Some)
                .ok_or_else(|| self.wrong(name, "must be a number")),
        }
    }

    fn whole(&self, name: &str, min: u64, max: u64) -> Checked<Option<u64>> {
        match self.map.get(name) {
            None => Ok(None),
            Some(value) => value
                .as_u64()
                .filter(|number| (min..=max).contains(number))
                .map(Some)
                .ok_or_else(|| {
                    self.wrong(name, &format!("must be a whole number from {min} to {max}"))
                }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{By, See, Shows, parse};
    use serde_json::{Value, json};

    fn krillion() -> Value {
        json!({
            "format": 1,
            "name": "Krillion",
            "round": { "every": "day", "at": "00:00", "in": "America/New_York" },
            "data": { "dives": {
                "list": {
                    "dive": { "number": "Dive", "min": 1 },
                    "prompts": { "rows": "Rounds", "one": "Round", "count": 7, "of": {
                        "answer": { "text": "Answer", "max": 60, "optional": true },
                        "points": { "number": "Points", "min": 0, "max": 100 },
                    } },
                },
                "each": 1, "see": "added", "shows": "who", "change": "owner", "one": "dive",
            } },
        })
    }

    /// `krillion` with one part replaced or, with null, removed.
    fn with(path: &str, value: Value) -> Result<super::Rules, String> {
        let mut rules = krillion();
        let (parent, name) = path.rsplit_once('/').unwrap();
        let parent = rules.pointer_mut(parent).unwrap().as_object_mut().unwrap();
        if value.is_null() {
            parent.remove(name);
        } else {
            parent.insert(name.into(), value);
        }
        parse(&rules.to_string())
    }

    #[test]
    fn the_guides_examples_are_accepted() {
        let rules = parse(&krillion().to_string()).unwrap();
        let dives = &rules.lists["dives"];
        assert_eq!((dives.see, dives.each), (See::Added, 1));
        assert_eq!(dives.shows, Shows::Who);
        assert_eq!(dives.change["prompts"], By::Owner);
        assert_eq!(dives.remove, None);
        assert!(dives.rounds);
        let jobs = parse(
            &json!({
                "format": 1, "name": "To do",
                "data": { "jobs": {
                    "list": {
                        "what": { "text": "What needs doing?" },
                        "done": { "yes": "Done", "starts": false },
                    },
                    "see": "everyone", "change": { "done": "anyone" }, "one": "job",
                } },
            })
            .to_string(),
        )
        .unwrap();
        let jobs = &jobs.lists["jobs"];
        assert_eq!((jobs.each, jobs.rounds), (100, false));
        assert_eq!(jobs.remove, Some(By::Owner));
        assert_eq!(jobs.change.keys().collect::<Vec<_>>(), ["done"]);
    }

    #[test]
    fn a_mistake_says_where_it_is() {
        for (path, value, says) in [
            ("/format", json!(2), "app.format"),
            ("/name", json!("  "), "app.name"),
            ("/store", json!({}), "app.store: isn't known"),
            ("/chat", json!({}), "app.chat.name"),
            (
                "/chat",
                json!({ "name": "Answers" }),
                "app.chat.follows: is required",
            ),
            (
                "/chat",
                json!({ "name": "Answers", "follows": "films" }),
                "app.chat.follows: isn't a list",
            ),
            ("/round/in", json!("Norway"), "app.round.in"),
            ("/round/at", json!("9:00"), "app.round.at"),
            ("/round/on", json!("monday"), "app.round.on"),
            ("/round/every", json!("week"), "app.round.on: is required"),
            ("/data/me", json!({}), "app.data.me: isn't a name"),
            ("/data/Dives", json!({}), "app.data.Dives: isn't a name"),
            (
                "/data/dives/see",
                Value::Null,
                "app.data.dives.see: is required",
            ),
            (
                "/data/dives/see",
                json!("all"),
                "app.data.dives.see: must be",
            ),
            ("/data/dives/hides", json!("who"), "app.data.dives.hides"),
            ("/data/dives/each", json!(1001), "app.data.dives.each"),
            ("/data/dives/once", json!("score"), "app.data.dives.once"),
            (
                "/data/dives/change",
                json!({ "score": "owner" }),
                "app.data.dives.change.score",
            ),
            (
                "/data/dives/list/at",
                json!({ "yes": "At" }),
                "app.data.dives.list.at: isn't a name",
            ),
            (
                "/data/dives/list/dive/text",
                json!("Dive"),
                "app.data.dives.list.dive: needs one kind",
            ),
            (
                "/data/dives/list/dive/starts",
                json!(0),
                "app.data.dives.list.dive.starts",
            ),
            (
                "/data/dives/list/prompts/of/more",
                json!({ "rows": "More", "of": { "a": { "yes": "A" } } }),
                "rows can't have rows",
            ),
            (
                "/data/dives/list/film",
                json!({ "entry": "Film", "list": "films" }),
                "no list called films",
            ),
        ] {
            let error = with(path, value).unwrap_err();
            assert!(error.contains(says), "{path}: {error}");
        }
    }

    #[test]
    fn a_seal_cant_be_written_with_a_hole_in_it() {
        // More than one, or removing one, lets someone look and start again.
        for (path, value) in [
            ("/data/dives/each", json!(2)),
            ("/data/dives/each", Value::Null),
            ("/data/dives/remove", json!("owner")),
            ("/data/dives/lasts", json!("always")),
            ("/round", Value::Null),
        ] {
            assert!(with(path, value.clone()).is_err(), "{path} {value}");
        }
    }

    #[test]
    fn a_chat_follows_a_list_that_more_than_its_owner_sees() {
        let chat = json!({ "name": "Answers", "follows": "dives" });
        let rules = with("/chat", chat.clone()).unwrap();
        assert_eq!(rules.chat.unwrap().follows, "dives");
        for (see, lasts) in [("owner", "round"), ("everyone", "always")] {
            let mut rules = krillion();
            rules["chat"] = chat.clone();
            let dives = rules["data"]["dives"].as_object_mut().unwrap();
            dives.insert("see".into(), json!(see));
            dives.insert("lasts".into(), json!(lasts));
            dives.remove("shows");
            let error = parse(&rules.to_string()).unwrap_err();
            assert!(error.contains("app.chat.follows"), "{error}");
        }
    }

    #[test]
    fn a_post_is_one_line_about_what_members_take_part_in() {
        let post = with("/post", json!({ "says": " It’s open ", "about": "dives" }));
        let post = post.unwrap().post.unwrap();
        assert_eq!((&*post.says, &*post.about), ("It’s open", "dives"));
        for (post, at) in [
            (json!({ "about": "dives" }), "app.post.says"),
            (json!({ "says": "a\nb", "about": "dives" }), "app.post.says"),
            (
                json!({ "says": "a".repeat(201), "about": "dives" }),
                "app.post.says",
            ),
            (json!({ "says": "Open" }), "app.post.about: is required"),
            (
                json!({ "says": "Open", "about": "tips" }),
                "app.post.about: isn't a list",
            ),
            (
                json!({ "says": "Open", "about": "dives", "at": "20:00" }),
                "app.post",
            ),
        ] {
            let error = with("/post", post).unwrap_err();
            assert!(error.contains(at), "{error}");
        }
    }

    #[test]
    fn a_list_cant_point_at_what_fewer_may_see() {
        let pair = |from: &str, to: &str, lasts: &str| {
            parse(
                &json!({
                    "format": 1, "name": "Pair",
                    "round": { "every": "day", "at": "00:00", "in": "Europe/Oslo" },
                    "data": {
                        "from": { "list": { "target": { "entry": "To", "list": "to" } },
                                  "see": from, "each": 1, "lasts": lasts },
                        "to": { "list": { "a": { "text": "A" } }, "see": to, "each": 1 },
                    },
                })
                .to_string(),
            )
        };
        for (from, fits) in [
            ("everyone", &["everyone"][..]),
            ("added", &["everyone"]),
            ("closed", &["everyone", "added", "closed"]),
            ("owner", &["everyone", "added", "closed", "owner"]),
        ] {
            for to in ["everyone", "added", "closed", "owner"] {
                let paired = pair(from, to, "round");
                assert_eq!(paired.is_ok(), fits.contains(&to), "{from} to {to}");
            }
        }
        // A list that goes on can point at earlier rounds.
        assert!(pair("everyone", "closed", "always").is_ok());
        assert!(pair("everyone", "owner", "always").is_err());
    }
}
