//! Saving what a member adds, changes and removes.
//!
//! Everything here runs in one transaction with the writer held, and the
//! server's clock is read inside it. So two devices at once can't both take
//! the last place, and nothing lands in a round that has closed.

use std::collections::{HashMap, HashSet, hash_map};

use serde_json::{Map, Value};
use sqlx::SqliteConnection;
use ss_core::{ChannelKind, Id};

use super::{
    App, item, may_point,
    rules::{By, List, See},
    sees_others,
};
use crate::{
    db::{
        self, NewChannel,
        apps::{self, Entry, Place},
        channels, users,
    },
    handlers::Error,
};

/// Changes in one command.
pub(crate) const MAX_CHANGES: usize = 50;
/// Bytes one app keeps on a server.
pub(crate) const MAX_APP: i64 = 50 * 1024 * 1024;
/// Bytes one member keeps in one app, so nobody can fill it for the others.
const MAX_MEMBER: i64 = 5 * 1024 * 1024;
/// Entries that one command may point at. Each is looked up.
const MAX_POINTERS: usize = 500;
/// How near now the time in an id must be to count as one.
const ID_TIME: i64 = 60 * 60 * 1000;

const CLOSED: Error = Error::Conflict("this round has closed");
const GONE: Error = Error::NotFound("that isn't there");

/// One change, as it was sent.
#[derive(Debug)]
pub(crate) enum Change {
    Add {
        list: String,
        id: Id,
        item: Map<String, Value>,
    },
    Edit {
        list: String,
        id: Id,
        to: Map<String, Value>,
    },
    Remove {
        list: String,
        id: Id,
    },
}

/// Who changes something, and when.
pub(crate) struct Changing<'a> {
    pub conn: &'a mut SqliteConnection,
    pub app: &'a App,
    pub user: Id,
    pub manager: bool,
    pub now: i64,
    /// The round the member was looking at.
    pub round: Option<&'a str>,
}

/// What a command has done so far.
struct Applying<'a> {
    by: Changing<'a>,
    /// The round that is open, if the app has rounds.
    open: Option<&'a str>,
    /// Lists this command has added to. What someone adds opens a seal for
    /// them once it is saved, and not for the rest of the command: that could
    /// still be refused, and then they have looked without adding.
    added: HashSet<String>,
    /// How many bytes each member's entries have grown.
    grown: HashMap<Id, i64>,
    /// The values members have used in a list's `once` field, by entry.
    used: HashMap<(String, Id), HashMap<Id, Value>>,
    pointers: usize,
    joined: Option<Joined>,
}

/// The chat of the open round, and everyone who may read it before `opens`.
pub(crate) struct Joined {
    pub channel: Id,
    pub members: Vec<Id>,
    pub opens: i64,
}

impl Changing<'_> {
    /// Applies `changes` in order. After an error the caller rolls back.
    /// Returns the chat this member may read now, if that is new.
    pub async fn apply(self, changes: Vec<Change>) -> Result<Option<Joined>, Error> {
        let open = self
            .app
            .rules
            .round
            .as_ref()
            .map(|rounds| rounds.open_at(self.now).day.to_string());
        let mut applying = Applying {
            by: self,
            open: open.as_deref(),
            added: HashSet::new(),
            grown: HashMap::new(),
            used: HashMap::new(),
            pointers: 0,
            joined: None,
        };
        if applying.already_saved(&changes).await? {
            return Ok(None);
        }
        for change in changes {
            match change {
                Change::Add { list, id, item } => applying.add(&list, id, item).await?,
                Change::Edit { list, id, to } => applying.edit(&list, id, to).await?,
                Change::Remove { list, id } => applying.remove(&list, id).await?,
            }
        }
        applying.fits().await?;
        Ok(applying.joined)
    }
}

/// Lets everyone who has added to the list that the chat follows into the chat
/// of the open round, and makes it for the first of them. An app can get its
/// chat in an update, when some have added theirs already.
pub(crate) async fn join_chat(
    conn: &mut SqliteConnection,
    app: &App,
    now: i64,
) -> Result<Option<Joined>, Error> {
    let (Some(chat), Some(rounds)) = (&app.rules.chat, &app.rules.round) else {
        return Ok(None);
    };
    let Some(list) = app.rules.lists.get(&chat.follows) else {
        return Ok(None);
    };
    let open = rounds.open_at(now);
    let round = open.day.to_string();
    let place = Place {
        app: app.id,
        list: &chat.follows,
        round: &round,
    };
    let added = apps::adders(conn, place).await?;
    let Some(&(first, _)) = added.first() else {
        return Ok(None);
    };
    let opens = if list.see.sealed() { open.closes } else { 0 };
    let channel = if let Some(channel) = channels::app_chat(conn, app.id, &round).await? {
        channel
    } else {
        let new = NewChannel {
            id: Id::generate(),
            kind: ChannelKind::App,
            name: chat.name.clone(),
            topic: None,
            parent_id: None,
            position: 0,
            voice_profile: None,
            voice_bitrate: None,
            user_limit: None,
            created_by: first,
        };
        let channel = channels::insert(conn, new).await?.id;
        channels::mark_app_chat(conn, channel, app.id, &round, opens).await?;
        channel
    };
    let mut members = channels::members(conn, channel).await?;
    // The same rule as for what the others added.
    if sees_others(list, false, true) {
        for (user, _) in added {
            if !members.contains(&user) {
                channels::add_member(conn, channel, user).await?;
                members.push(user);
            }
        }
    }
    Ok(Some(Joined {
        channel,
        members,
        opens,
    }))
}

impl<'a> Applying<'a> {
    /// Whether there is room for what has grown. What shrinks always fits.
    async fn fits(&mut self) -> Result<(), Error> {
        let app = self.by.app.id;
        let grown: i64 = self.grown.values().sum();
        for (user, grown_by) in &self.grown {
            let (all, theirs) = apps::size(self.by.conn, app, *user).await?;
            if grown > 0 && all > MAX_APP {
                return Err(Error::Conflict("this app is full"));
            }
            if *grown_by > 0 && theirs > MAX_MEMBER {
                return Err(Error::Conflict(if *user == self.by.user {
                    "you have filled your part of this app"
                } else {
                    "whoever added that has filled their part of this app"
                }));
            }
        }
        Ok(())
    }

    /// Whether this is a command that was sent again. All of it is saved or
    /// none, so an entry it adds shows that the rest went in too.
    async fn already_saved(&mut self, changes: &[Change]) -> Result<bool, Error> {
        let mut adds = 0;
        for change in changes {
            if let Change::Add { list, id, .. } = change {
                let saved = apps::entry(self.by.conn, self.by.app.id, *id)
                    .await?
                    .is_some_and(|entry| entry.user_id == self.by.user && entry.list == *list);
                if !saved {
                    return Ok(false);
                }
                adds += 1;
            }
        }
        Ok(adds > 0)
    }

    fn list(&self, name: &str) -> Result<&'a List, Error> {
        self.by
            .app
            .rules
            .lists
            .get(name)
            .ok_or(Error::NotFound("the app has no such list"))
    }

    /// The round to save in, or empty for a list that goes on.
    fn round(&self, list: &List) -> Result<&'a str, Error> {
        if !list.rounds {
            return Ok("");
        }
        match self.open {
            Some(open) if self.by.round == Some(open) => Ok(open),
            _ => Err(CLOSED),
        }
    }

    /// Whether an entry's round has closed. After the clock has been put
    /// right there can be entries in a round that is still to come.
    fn closed(&self, entry: &Entry) -> bool {
        self.open.is_some_and(|open| entry.round.as_str() < open)
    }

    fn may(&self, by: By, owner: Option<Id>) -> bool {
        match by {
            By::Anyone => true,
            By::Manager => self.by.manager,
            By::Owner => owner == Some(self.by.user),
        }
    }

    async fn add(&mut self, name: &str, id: Id, sent: Map<String, Value>) -> Result<(), Error> {
        let list = self.list(name)?;
        let round = self.round(list)?;
        let user = self.by.user;
        if !self.may(list.add, None) {
            return Err(Error::Forbidden("only a manager can add here"));
        }
        // Ids are often made from the time, and this one is shown to others.
        let time = i64::try_from(id.timestamp_ms()).unwrap_or(i64::MAX);
        if (time - self.by.now).abs() < ID_TIME {
            return Err(Error::Invalid("an entry's id must be random"));
        }
        let new = item::new(&list.fields, sent).map_err(Error::Refused)?;
        let text = written(&new)?;
        let place = Place {
            app: self.by.app.id,
            list: name,
            round,
        };
        let own = apps::count_of(self.by.conn, place, user).await?;
        if u64::try_from(own).unwrap_or(u64::MAX) >= list.each {
            return Err(Error::Refused(if list.each == 1 {
                "you have already added yours".into()
            } else {
                format!("you can add at most {}", list.each)
            }));
        }
        self.once(name, list, place, user, id, &new).await?;
        self.pointers(name, list, round, &new).await?;
        apps::add(self.by.conn, place, id, user, self.by.now, &text)
            .await
            .map_err(|error| match error {
                db::Error::Conflict => Error::Invalid("that entry id is taken"),
                error => error.into(),
            })?;
        set_pointers(self.by.conn, self.by.app, name, id, &new).await?;
        if self
            .by
            .app
            .rules
            .chat
            .as_ref()
            .is_some_and(|chat| chat.follows == name)
        {
            self.joined = Box::pin(join_chat(self.by.conn, self.by.app, self.by.now)).await?;
        }
        self.added.insert(name.to_owned());
        *self.grown.entry(user).or_default() += bytes(&text);
        Ok(())
    }

    async fn edit(&mut self, name: &str, id: Id, sent: Map<String, Value>) -> Result<(), Error> {
        let app = self.by.app;
        let list = self.list(name)?;
        let entry = self.visible(name, id).await?.ok_or(GONE)?;
        if self.round(list)? != entry.round {
            return Err(CLOSED);
        }
        if sent.is_empty() {
            return Err(Error::Invalid("there is nothing to change"));
        }
        let to = item::some(&list.fields, sent).map_err(Error::Refused)?;
        for field in to.keys() {
            let may = list
                .change
                .get(field)
                .is_some_and(|by| self.may(*by, Some(entry.user_id)));
            if !may {
                return Err(Error::Forbidden("you can't change that"));
            }
        }
        let place = Place {
            app: app.id,
            list: name,
            round: &entry.round,
        };
        self.once(name, list, place, entry.user_id, id, &to).await?;
        self.pointers(name, list, &entry.round, &to).await?;
        let mut item = read(&entry)?;
        item.extend(to);
        let text = written(&item)?;
        // Nobody else has seen it yet when it's closed, so there's no mark.
        let changed = (list.see != See::Closed).then_some(self.by.now);
        apps::update(self.by.conn, app.id, id, changed, &text).await?;
        set_pointers(self.by.conn, app, name, id, &item).await?;
        *self.grown.entry(entry.user_id).or_default() += bytes(&text) - bytes(&entry.item);
        Ok(())
    }

    async fn remove(&mut self, name: &str, id: Id) -> Result<(), Error> {
        let list = self.list(name)?;
        let entry = self.visible(name, id).await?.ok_or(GONE)?;
        if self.round(list)? != entry.round {
            return Err(CLOSED);
        }
        let Some(by) = list.remove else {
            return Err(Error::Forbidden("nothing can be removed here"));
        };
        if !self.by.manager && !self.may(by, Some(entry.user_id)) {
            return Err(Error::Forbidden("you can't remove that"));
        }
        erase(self.by.conn, self.by.app, id).await?;
        *self.grown.entry(entry.user_id).or_default() -= bytes(&entry.item);
        if let Some(used) = self.used.get_mut(&(name.to_owned(), entry.user_id)) {
            used.remove(&id);
        }
        Ok(())
    }

    /// The entry, if this member may see it.
    async fn visible(&mut self, name: &str, id: Id) -> Result<Option<Entry>, Error> {
        let list = self.list(name)?;
        let entry = apps::entry(self.by.conn, self.by.app.id, id).await?;
        let Some(entry) = entry.filter(|entry| entry.list == name) else {
            return Ok(None);
        };
        if entry.user_id == self.by.user {
            return Ok(Some(entry));
        }
        let place = Place {
            app: self.by.app.id,
            list: name,
            round: &entry.round,
        };
        let added = !(self.added.contains(name) && self.open == Some(entry.round.as_str()))
            && apps::count_of(self.by.conn, place, self.by.user).await? > 0;
        Ok(sees_others(list, self.closed(&entry), added).then_some(entry))
    }

    /// Checks what an entry points at. The answer is the same for something
    /// hidden and something that isn't there.
    async fn pointers(
        &mut self,
        name: &str,
        list: &List,
        round: &str,
        item: &Map<String, Value>,
    ) -> Result<(), Error> {
        let mut members = None;
        for (label, points) in item::pointers(&list.fields, item) {
            self.pointers += 1;
            if self.pointers > MAX_POINTERS {
                return Err(Error::Invalid("that points at too much at once"));
            }
            let there = match points {
                item::Points::Person(user) => {
                    if members.is_none() {
                        let ids = users::active_member_ids(self.by.conn).await?;
                        members = Some(ids.into_iter().collect::<HashSet<_>>());
                    }
                    members
                        .as_ref()
                        .is_some_and(|members| members.contains(&user))
                }
                item::Points::Entry(target, id) => {
                    let to = self.list(target)?;
                    let rounds = list.rounds && to.rounds;
                    let entry = self
                        .visible(target, id)
                        .await?
                        .filter(|entry| !rounds || entry.round == round);
                    // This member sees it. Those who see this entry must too.
                    if let Some(entry) = &entry
                        && !self.closed(entry)
                        && !may_point(list.see, to.see, name == target)
                    {
                        return Err(Error::Refused(format!("{label}: is still sealed")));
                    }
                    entry.is_some()
                }
            };
            if !there {
                return Err(Error::Refused(format!("{label}: isn't there")));
            }
        }
        Ok(())
    }

    /// A member uses each value once in the field that says so. `to` is what
    /// `entry` gets.
    async fn once(
        &mut self,
        name: &str,
        list: &List,
        place: Place<'_>,
        member: Id,
        entry: Id,
        to: &Map<String, Value>,
    ) -> Result<(), Error> {
        let Some((field, value)) = list
            .once
            .as_ref()
            .and_then(|field| Some((field, to.get(field)?)))
        else {
            return Ok(());
        };
        let used = match self.used.entry((name.to_owned(), member)) {
            hash_map::Entry::Occupied(used) => used.into_mut(),
            hash_map::Entry::Vacant(empty) => {
                let mut used = HashMap::new();
                for other in apps::of_member(self.by.conn, place, member).await? {
                    let value = read(&other)?.remove(field).unwrap_or_default();
                    used.insert(other.id, value);
                }
                empty.insert(used)
            }
        };
        if !value.is_null()
            && used
                .iter()
                .any(|(other, used)| *other != entry && used == value)
        {
            return Err(Error::Refused(format!(
                "{}: you have already used that one",
                list.fields[field].label
            )));
        }
        used.insert(entry, value.clone());
        Ok(())
    }
}

fn bytes(item: &str) -> i64 {
    i64::try_from(item.len()).unwrap_or(i64::MAX)
}

fn read(entry: &Entry) -> Result<Map<String, Value>, Error> {
    serde_json::from_str(&entry.item).map_err(|_| db::Error::Corrupt("app entry").into())
}

fn written(item: &Map<String, Value>) -> Result<String, Error> {
    let text = serde_json::to_string(item)
        .map_err(|_| Error::Database(db::Error::Corrupt("app entry")))?;
    if text.len() > item::MAX_ITEM {
        return Err(Error::Invalid("that is more than one entry can hold"));
    }
    Ok(text)
}

async fn set_pointers(
    conn: &mut SqliteConnection,
    app: &App,
    list: &str,
    entry: Id,
    item: &Map<String, Value>,
) -> Result<(), Error> {
    let Some(list) = app.rules.lists.get(list) else {
        return Ok(());
    };
    if !item::has_entries(&list.fields) {
        return Ok(());
    }
    let targets: Vec<Id> = item::pointers(&list.fields, item)
        .into_iter()
        .filter_map(|(_, points)| match points {
            item::Points::Entry(_, id) => Some(id),
            item::Points::Person(_) => None,
        })
        .collect();
    apps::set_pointers(conn, app.id, entry, &targets).await?;
    Ok(())
}

/// Removes an entry and empties every field that pointed at it. Those aren't
/// marked as changed: nobody changed them.
async fn erase(conn: &mut SqliteConnection, app: &App, id: Id) -> Result<(), Error> {
    let pointing = apps::pointing_at(conn, app.id, id).await?;
    apps::remove(conn, app.id, id).await?;
    let text = id.to_string();
    for entry in pointing.into_iter().filter(|entry| entry.id != id) {
        let Some(list) = app.rules.lists.get(&entry.list) else {
            continue;
        };
        let mut item = read(&entry)?;
        if item::forget(&list.fields, &mut item, &text) {
            apps::update(conn, app.id, entry.id, entry.changed, &written(&item)?).await?;
            set_pointers(conn, app, &entry.list, entry.id, &item).await?;
        }
    }
    Ok(())
}

/// Removes everything `user` has added in every app, for an account that is
/// deleted. It can't sign in again, so it needs no mark in a sealed round.
pub(crate) async fn forget_member(conn: &mut SqliteConnection, user: Id) -> Result<(), Error> {
    let mut app: Option<App> = None;
    for (id, entry) in apps::everything_of(conn, user).await? {
        if app.as_ref().is_none_or(|app| app.id != id) {
            // Also in an app that can still be brought back.
            app = App::load_kept(conn, id).await?;
        }
        if let Some(app) = &app {
            erase(conn, app, entry).await?;
        }
    }
    Ok(())
}
