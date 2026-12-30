//! What a new version of an app may change about the data that is there.
//!
//! Members trusted the old rules when they added something, so a new version
//! can't show more of it, end a round at another time, or lose any of it.

use serde_json::Value;

use super::rules::{Field, Fields, Kind, List, Rules, See};

/// Fields to give the entries that are there: the list, the field and its
/// value.
pub(crate) type Added = Vec<(String, String, Value)>;

/// Compares the rules. The error is for the app's author.
pub(crate) fn compare(old: &Rules, new: &Rules) -> Result<Added, String> {
    if old.round != new.round {
        return Err("app.round: can't change in an update".into());
    }
    if let (Some(was), Some(is)) = (&old.chat, &new.chat)
        && was.follows != is.follows
    {
        return Err("app.chat.follows: can't change in an update".into());
    }
    let mut added = Vec::new();
    for (name, was) in &old.lists {
        let at = format!("app.data.{name}");
        let is = new
            .lists
            .get(name)
            .ok_or_else(|| format!("{at}: can't be taken away. Keep it, and stop using it"))?;
        list(&at, was, is)?;
        fields(&format!("{at}.list"), &was.fields, &is.fields)?;
        for (field, is) in &is.fields {
            if was.fields.contains_key(field) {
                continue;
            }
            if is.starts.is_none() && !is.optional {
                return Err(format!(
                    "{at}.list.{field}: is new, so it must be optional or have starts"
                ));
            }
            let value = is.starts.clone().unwrap_or(Value::Null);
            added.push((name.clone(), field.clone(), value));
        }
    }
    Ok(added)
}

fn list(at: &str, old: &List, new: &List) -> Result<(), String> {
    if new.see < old.see {
        return Err(format!("{at}.see: can't show more than before"));
    }
    if old.see != See::Everyone && new.shows > old.shows {
        return Err(format!("{at}.shows: can't tell more than before"));
    }
    if new.rounds != old.rounds {
        return Err(format!("{at}.lasts: can't change in an update"));
    }
    Ok(())
}

/// Every field that was there still is, with the same kind of value.
fn fields(at: &str, old: &Fields, new: &Fields) -> Result<(), String> {
    for (name, was) in old {
        let at = format!("{at}.{name}");
        let is = new
            .get(name)
            .ok_or_else(|| format!("{at}: can't be taken away. Keep it, and stop using it"))?;
        field(&at, was, is)?;
    }
    Ok(())
}

fn field(at: &str, old: &Field, new: &Field) -> Result<(), String> {
    if old.optional && !new.optional {
        return Err(format!("{at}: must stay optional"));
    }
    match (&old.kind, &new.kind) {
        (Kind::Text { .. }, Kind::Text { .. })
        | (Kind::Number { .. }, Kind::Number { .. })
        | (Kind::Yes, Kind::Yes)
        | (Kind::Pick(_), Kind::Pick(_))
        | (Kind::Day, Kind::Day)
        | (Kind::Person, Kind::Person) => Ok(()),
        (Kind::Entry(was), Kind::Entry(is)) if was == is => Ok(()),
        (Kind::Rows { of: was, .. }, Kind::Rows { of: is, .. }) => {
            fields(&format!("{at}.of"), was, is)?;
            match is.keys().find(|name| !was.contains_key(*name)) {
                Some(name) => Err(format!("{at}.of.{name}: rows can't get new fields")),
                None => Ok(()),
            }
        }
        _ => Err(format!("{at}: can't become another kind of field")),
    }
}

#[cfg(test)]
mod tests {
    use super::compare;
    use crate::apps::rules::parse;
    use serde_json::{Value, json};

    fn old() -> Value {
        json!({
            "format": 1, "name": "Dives",
            "round": { "every": "day", "at": "00:00", "in": "America/New_York" },
            "data": {
                "dives": {
                    "list": {
                        "score": { "number": "Score" },
                        "note": { "text": "Note", "optional": true },
                        "rows": { "rows": "Rounds", "of": { "word": { "text": "Word" } } },
                    },
                    "see": "added", "each": 1, "shows": "count",
                },
                "tips": {
                    "list": { "tip": { "text": "Tip" } },
                    "see": "everyone", "lasts": "always",
                },
                "votes": {
                    "list": { "tip": { "entry": "Tip", "list": "tips" } },
                    "see": "owner", "lasts": "always",
                },
                "guesses": {
                    "list": { "guess": { "text": "Guess" } }, "see": "everyone",
                },
            },
            "chat": { "name": "Answers", "follows": "dives" },
        })
    }

    fn with(at: &str, value: Option<Value>) -> Result<super::Added, String> {
        let mut new = old();
        let (parent, name) = at.rsplit_once('/').unwrap();
        let parent = new.pointer_mut(parent).unwrap().as_object_mut().unwrap();
        match value {
            Some(value) => parent.insert(name.to_owned(), value),
            None => parent.remove(name),
        };
        compare(
            &parse(&old().to_string()).unwrap(),
            &parse(&new.to_string()).unwrap(),
        )
    }

    #[test]
    fn a_new_version_can_add_and_change_words() {
        assert_eq!(with("/name", Some(json!("Krill"))), Ok(vec![]));
        assert_eq!(with("/chat/name", Some(json!("Talk"))), Ok(vec![]));
        assert_eq!(with("/chat", None), Ok(vec![]));
        let field = json!({ "text": "Where", "optional": true });
        assert_eq!(
            with("/data/dives/list/place", Some(field)),
            Ok(vec![("dives".into(), "place".into(), Value::Null)])
        );
        let field = json!({ "yes": "Done", "starts": false });
        assert_eq!(
            with("/data/tips/list/done", Some(field)),
            Ok(vec![("tips".into(), "done".into(), json!(false))])
        );
        let list = json!({ "list": { "a": { "yes": "A" } }, "see": "everyone" });
        assert_eq!(with("/data/more", Some(list)), Ok(vec![]));
        // More hidden than before is fine.
        assert_eq!(with("/data/dives/see", Some(json!("closed"))), Ok(vec![]));
        assert_eq!(with("/data/dives/shows", None), Ok(vec![]));
        assert_eq!(with("/data/tips/list/tip/max", Some(json!(9))), Ok(vec![]));
    }

    #[test]
    fn a_new_version_cant_show_more_or_lose_anything() {
        for (at, value, expected) in [
            ("/round/at", Some(json!("01:00")), "app.round"),
            ("/round/in", Some(json!("Europe/Oslo")), "app.round"),
            ("/chat/follows", Some(json!("guesses")), "app.chat.follows"),
            (
                "/data/dives/shows",
                Some(json!("who")),
                "app.data.dives.shows",
            ),
            (
                "/data/votes/see",
                Some(json!("everyone")),
                "app.data.votes.see",
            ),
            (
                "/data/votes/shows",
                Some(json!("who")),
                "app.data.votes.shows",
            ),
            (
                "/data/tips/lasts",
                Some(json!("round")),
                "app.data.tips.lasts",
            ),
            ("/data/votes", None, "app.data.votes"),
            ("/data/dives/list/score", None, "app.data.dives.list.score"),
            (
                "/data/dives/list/score",
                Some(json!({ "text": "Score" })),
                "app.data.dives.list.score",
            ),
            (
                "/data/dives/list/note",
                Some(json!({ "text": "Note" })),
                "app.data.dives.list.note",
            ),
            (
                "/data/dives/list/new",
                Some(json!({ "text": "New" })),
                "app.data.dives.list.new",
            ),
            (
                "/data/dives/list/rows/of/new",
                Some(json!({ "text": "New", "optional": true })),
                "app.data.dives.list.rows.of.new",
            ),
            (
                "/data/votes/list/tip/list",
                Some(json!("votes")),
                "app.data.votes.list.tip",
            ),
        ] {
            let error = with(at, value).unwrap_err();
            assert!(error.starts_with(expected), "{at}: {error}");
        }
        // A seal never opens early, whatever the new version says.
        let mut new = old();
        new["data"]["dives"]["see"] = json!("everyone");
        let (old, new) = (old().to_string(), new.to_string());
        let error = compare(&parse(&old).unwrap(), &parse(&new).unwrap()).unwrap_err();
        assert!(error.starts_with("app.data.dives.see"), "{error}");
    }
}
