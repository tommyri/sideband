//! Sending devices what their member may see of an app, and what changes.
//!
//! [`Watches`] remembers what each device was last sent. When something may
//! have changed it works out what the member may see now and sends the
//! difference, so a change they may not know about sends nothing at all.
//! What may have changed: an entry, a round that starts, and who holds which
//! role.
//!
//! Which apps there are goes out the same way, to devices that ask for it.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use jiff::civil::Date;
use prost::Message;
use sqlx::{Connection, SqliteConnection};
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, server_envelope::Msg},
    validate::id_to_bytes,
};
use tokio::sync::{Notify, watch};

use super::{App, KEPT_MS, may_use, rounds::Round, rules::Shows, sees_others};
use crate::{
    db::{
        self,
        apps::{self, AppInfo, Entry, Place},
        channels, users,
    },
    handlers::Error,
    perms::PermissionService,
    registry::ConnectionRegistry,
    snapshot,
};

/// Apps and rounds one connection follows at once.
const MAX_WATCHES: usize = 64;
/// Entries of others that a view gets from one list.
const MAX_ENTRIES: i64 = 500;
/// Bytes of others' entries in a view, shared evenly between the app's lists.
/// Not by need: then a small list would tell how full a hidden one is.
const MAX_VIEW: usize = 4 * 1024 * 1024;
/// Entries in one frame, in bytes. Well under the longest frame, which also
/// holds one more entry and the names around it. The largest view must take
/// fewer frames than a connection may have waiting.
const FRAME: usize = 512 * 1024;
/// Longest sleep, so a changed system clock is noticed.
const LONGEST_SLEEP: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(5);
/// How soon to look again at a device that reads slowly.
const CATCH_UP: Duration = Duration::from_millis(200);
/// A clock that goes back by less than this is put right, not trusted.
const CLOCK_STEP: i64 = 60 * 60 * 1000;

/// A connection, and the id it chose for what it follows.
type Key = (Id, u32);
/// A list by name, in a round if it belongs to rounds.
type InRound = (Option<Date>, String);

/// What every connected device follows.
pub(crate) struct Watches {
    perms: Arc<PermissionService>,
    registry: Arc<ConnectionRegistry>,
    /// Held from reading an app until its updates are queued, so they reach
    /// each device in order.
    open: tokio::sync::Mutex<HashMap<Key, Watch>>,
    /// Devices that follow which apps there are.
    lists: tokio::sync::Mutex<HashMap<Id, Listed>>,
    /// Which apps there are, or who can use them, may have changed.
    list_touched: AtomicBool,
    /// Apps where something may have changed.
    touched: parking_lot::Mutex<HashSet<Id>>,
    wake: Notify,
    /// For whoever posts when a round is done.
    changed: Notify,
    latest: parking_lot::Mutex<i64>,
}

struct Watch {
    app: Id,
    user: Id,
    /// A round someone chose. `None` follows the open one.
    day: Option<Date>,
    sent: Option<Sent>,
    /// When the round that shows closes, if it is open.
    until: Option<i64>,
    /// The device hasn't read what it was sent, so it gets one update later
    /// instead of many now.
    behind: bool,
}

/// A device that follows which apps there are, by connection.
struct Listed {
    user: Id,
    sent: Option<Vec<v1::InstalledApp>>,
    behind: bool,
}

/// What a device has.
#[derive(Debug, PartialEq)]
struct Sent {
    round: Option<v1::AppRound>,
    chat: Option<Id>,
    manager: bool,
    lists: BTreeMap<String, SentList>,
}

#[derive(Debug, Default, PartialEq)]
struct SentList {
    /// Each entry with its version. Versions never repeat within an app.
    entries: HashMap<Id, i64>,
    facts: v1::AppListFacts,
}

/// Everything a member may see of an app in one round.
#[derive(Debug)]
struct View {
    round: Option<v1::AppRound>,
    chat: Option<(Id, v1::AppChat)>,
    manager: bool,
    lists: BTreeMap<String, Seen>,
}

#[derive(Debug)]
struct Seen {
    entries: Vec<Arc<Entry>>,
    facts: v1::AppListFacts,
}

/// What is the same for everyone in one list and round.
struct Shared {
    newest: Vec<Arc<Entry>>,
    count: u32,
    who: Vec<Id>,
    /// Who took part lately and is still here, whether or not they have now.
    regulars: Vec<Id>,
}

impl Watches {
    pub fn new(perms: Arc<PermissionService>, registry: Arc<ConnectionRegistry>) -> Self {
        Self {
            perms,
            registry,
            open: tokio::sync::Mutex::default(),
            lists: tokio::sync::Mutex::default(),
            list_touched: AtomicBool::new(false),
            touched: parking_lot::Mutex::default(),
            wake: Notify::new(),
            changed: Notify::new(),
            latest: parking_lot::Mutex::new(i64::MIN),
        }
    }

    /// The time in milliseconds. A clock that is set back a little stands
    /// still instead, so a round that has opened its seals doesn't start
    /// again.
    pub fn now(&self) -> i64 {
        let now = self.perms.pool().now().as_millis();
        let mut latest = self.latest.lock();
        if now < *latest && latest.saturating_sub(now) < CLOCK_STEP {
            return *latest;
        }
        *latest = now;
        now
    }

    /// Something in `app` may have changed.
    pub fn touch(&self, app: Id) {
        self.touched.lock().insert(app);
        self.wake.notify_one();
        self.changed.notify_one();
    }

    /// Waits until something in an app may have changed, or who can use it.
    pub async fn changed(&self) {
        self.changed.notified().await;
    }

    /// Which apps there are, or what is said about one, may have changed.
    pub fn touch_list(&self) {
        self.list_touched.store(true, Ordering::Relaxed);
        self.wake.notify_one();
        self.changed.notify_one();
    }

    /// Sends which apps there are, now and after each change.
    pub async fn watch_list(&self, conn: Id, user: Id) -> Result<(), Error> {
        let mut lists = self.lists.lock().await;
        lists.insert(
            conn,
            Listed {
                user,
                sent: None,
                behind: false,
            },
        );
        Ok(self.tell_lists(&mut lists, Some(conn)).await?)
    }

    /// Sends the list to each device where it is another one than before, or
    /// to just one.
    async fn tell_lists(
        &self,
        lists: &mut HashMap<Id, Listed>,
        only: Option<Id>,
    ) -> Result<(), db::Error> {
        lists.retain(|conn, list| self.connected(list.user, *conn));
        if lists.is_empty() {
            return Ok(());
        }
        let apps = apps::all(&mut *self.perms.pool().read().await?).await?;
        let now = self.now();
        for (conn, list) in lists.iter_mut() {
            if only.is_some_and(|only| only != *conn) {
                continue;
            }
            list.behind = self.registry.is_behind(*conn);
            if list.behind {
                continue;
            }
            let shown = installed(&self.perms, &apps, list.user, now);
            if list.sent.as_ref() != Some(&shown) {
                let updated = v1::AppsUpdated {
                    apps: shown.clone(),
                };
                self.registry
                    .enqueue(*conn, frame(Msg::AppsUpdated(updated)));
                list.sent = Some(shown);
            }
        }
        Ok(())
    }

    /// Starts to follow an app, or moves `key` to another app or round, and
    /// sends all of it.
    pub async fn watch(&self, key: Key, user: Id, app: Id, day: Option<Date>) -> Result<(), Error> {
        let mut watches = self.open.lock().await;
        watches.retain(|(conn, _), watch| self.connected(watch.user, *conn));
        let others = watches
            .keys()
            .filter(|other| other.0 == key.0 && **other != key)
            .count();
        if others >= MAX_WATCHES {
            return Err(Error::Conflict("too many apps are open at once"));
        }
        watches.insert(
            key,
            Watch {
                app,
                user,
                day,
                sent: None,
                until: None,
                behind: false,
            },
        );
        let told = self.tell(&mut watches, app, Some(key)).await;
        if told.is_err() {
            watches.remove(&key);
        }
        // The timer doesn't know about this one yet.
        self.wake.notify_one();
        Ok(told?)
    }

    /// Something about the server's members may have changed.
    pub async fn touch_all(&self) {
        let watches = self.open.lock().await;
        self.touched
            .lock()
            .extend(watches.values().map(|watch| watch.app));
        self.touch_list();
    }

    pub async fn unwatch(&self, key: Key) {
        self.open.lock().await.remove(&key);
    }

    fn connected(&self, user: Id, conn: Id) -> bool {
        self.registry.connection_ids(user).contains(&conn)
    }

    /// Runs until the server stops or is dropped.
    pub fn start(self: &Arc<Self>, mut stop: watch::Receiver<bool>) {
        let watches = Arc::clone(self);
        tokio::spawn(async move {
            tokio::select! {
                biased;
                _ = stop.changed() => {}
                () = watches.run() => {}
            }
        });
    }

    async fn run(&self) {
        let mut roles = self.perms.changes();
        loop {
            let sleep = match self.tell_changed().await {
                Ok(sleep) => sleep,
                Err(error) => {
                    tracing::warn!(%error, "app updates were not sent");
                    RETRY
                }
            };
            tokio::select! {
                () = tokio::time::sleep(sleep) => {}
                () = self.wake.notified() => {}
                changed = roles.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    self.touch_all().await;
                }
            }
        }
    }

    /// Tells everyone who follows an app that was touched, or whose round has
    /// closed. Returns how long until the next one closes.
    async fn tell_changed(&self) -> Result<Duration, db::Error> {
        let lists_behind = {
            let mut lists = self.lists.lock().await;
            let touched = self.list_touched.swap(false, Ordering::Relaxed);
            if (touched || lists.values().any(|list| list.behind))
                && let Err(error) = self.tell_lists(&mut lists, None).await
            {
                self.list_touched.store(true, Ordering::Relaxed);
                return Err(error);
            }
            lists.values().any(|list| list.behind)
        };
        let mut watches = self.open.lock().await;
        let now = self.now();
        let mut apps = std::mem::take(&mut *self.touched.lock());
        apps.extend(
            watches
                .values()
                .filter(|watch| watch.until.is_some_and(|until| until <= now))
                .map(|watch| watch.app),
        );
        let caught_up: Vec<(Key, Id)> = watches
            .iter()
            .filter(|(key, watch)| {
                watch.behind && !apps.contains(&watch.app) && !self.registry.is_behind(key.0)
            })
            .map(|(key, watch)| (*key, watch.app))
            .collect();
        let mut failed = None;
        for (key, app) in caught_up {
            if let Err(error) = self.tell(&mut watches, app, Some(key)).await {
                failed = Some(error);
            }
        }
        for app in apps {
            if let Err(error) = self.tell(&mut watches, app, None).await {
                self.touched.lock().insert(app);
                failed = Some(error);
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
        let now = self.now();
        let longest = if lists_behind || watches.values().any(|watch| watch.behind) {
            CATCH_UP
        } else {
            LONGEST_SLEEP
        };
        Ok(watches
            .values()
            .filter_map(|watch| watch.until)
            .map(|until| Duration::from_millis(u64::try_from(until - now).unwrap_or(0)))
            .fold(longest, Duration::min))
    }

    /// Sends the difference in `app` to each device that follows it, or to
    /// just one.
    async fn tell(
        &self,
        watches: &mut HashMap<Key, Watch>,
        app: Id,
        only: Option<Key>,
    ) -> Result<(), db::Error> {
        watches.retain(|(conn, _), watch| watch.app != app || self.connected(watch.user, *conn));
        let mut keys: Vec<(Id, Key)> = watches
            .iter()
            .filter(|(key, watch)| watch.app == app && only.is_none_or(|only| only == **key))
            .map(|(key, watch)| (watch.user, *key))
            .collect();
        // One member at a time, so what is theirs is read once.
        keys.sort_unstable();
        if keys.is_empty() {
            return Ok(());
        }
        let mut conn = self.perms.pool().read().await?;
        let mut tx = conn.begin().await?;
        let app = App::load(&mut tx, app).await?;
        let mut looking = Looking {
            members: users::active_member_ids(&mut tx)
                .await?
                .into_iter()
                .collect(),
            conn: &mut tx,
            perms: &self.perms,
            now: self.now(),
            shared: HashMap::new(),
            own: (Id::nil(), HashMap::new()),
        };
        for (_, key) in keys {
            let Some(watch) = watches.get_mut(&key) else {
                continue;
            };
            let (conn, watch_id) = key;
            let Some(app) = app
                .as_ref()
                .filter(|app| app.may_use(&self.perms, watch.user))
            else {
                watches.remove(&key);
                let ended = Msg::AppWatchEnded(v1::AppWatchEnded { watch_id });
                self.registry.enqueue(conn, frame(ended));
                continue;
            };
            watch.behind = self.registry.is_behind(conn);
            if watch.behind {
                // A close that has passed would wake the timer again at once.
                // The device gets the new round when it has caught up.
                watch.until = None;
                continue;
            }
            let view = looking.view(app, watch.user, watch.day).await?;
            watch.until = view
                .round
                .as_ref()
                .filter(|round| round.open)
                .map(|round| round.closes);
            for update in updates(watch_id, watch.sent.as_ref(), &view) {
                self.registry.enqueue(conn, frame(Msg::AppUpdate(update)));
            }
            watch.sent = Some(view.sent());
        }
        Ok(())
    }
}

/// What `user` may know about the apps here. Someone who manages apps gets all
/// of them, and everyone else only those they can use.
fn installed(
    perms: &PermissionService,
    apps: &[AppInfo],
    user: Id,
    now: i64,
) -> Vec<v1::InstalledApp> {
    let manager = perms.holds(user, None, Permissions::MANAGE_APPS);
    apps.iter()
        // Its time is out, and it is deleted within the hour.
        .filter(|app| app.removed_at.is_none_or(|at| at + KEPT_MS > now))
        .filter_map(|app| {
            let can_use = app.removed_at.is_none() && may_use(perms, app.only_for.as_deref(), user);
            (can_use || manager).then(|| v1::InstalledApp {
                id: id_to_bytes(app.id),
                name: app.name.clone(),
                version: app.version.clone(),
                author: app.author.clone(),
                file_hash: app.hash.clone().into(),
                file_size: app.size,
                places: app
                    .places
                    .split(',')
                    .map(|place| place_of(place).into())
                    .collect(),
                can_use,
                installed_by: id_to_bytes(app.installed_by),
                settings: manager.then(|| v1::AppSettings {
                    revision: app.revision,
                    everyone: app.only_for.is_none(),
                    role_ids: app
                        .only_for
                        .iter()
                        .flatten()
                        .copied()
                        .map(id_to_bytes)
                        .collect(),
                    installed_at: app.installed_at,
                    removed_at: app.removed_at,
                    deletes_at: app.removed_at.map(|at| at + KEPT_MS),
                    post_channel_id: app.post_channel.map(id_to_bytes),
                }),
            })
        })
        .collect()
}

fn place_of(place: &str) -> v1::AppPlace {
    match place {
        "line" => v1::AppPlace::Line,
        "card" => v1::AppPlace::Card,
        "beside" => v1::AppPlace::Beside,
        "room" => v1::AppPlace::Room,
        _ => v1::AppPlace::Unspecified,
    }
}

fn frame(msg: Msg) -> v1::ServerEnvelope {
    v1::ServerEnvelope {
        request_id: 0,
        msg: Some(msg),
    }
}

/// One moment in the database, for everyone who is told about it.
struct Looking<'a> {
    conn: &'a mut SqliteConnection,
    perms: &'a PermissionService,
    members: HashSet<Id>,
    now: i64,
    shared: HashMap<InRound, Shared>,
    /// What one member added themselves. Only the latest member's is kept.
    own: (Id, HashMap<InRound, Vec<Arc<Entry>>>),
}

impl Looking<'_> {
    /// What `user` may see, in the round of `day` or else the open one.
    async fn view(&mut self, app: &App, user: Id, day: Option<Date>) -> Result<View, db::Error> {
        let open = app
            .rules
            .round
            .as_ref()
            .map(|rounds| rounds.open_at(self.now));
        let round = app
            .rules
            .round
            .as_ref()
            .zip(open)
            .map(|(rounds, open)| day.map_or(open, |day| rounds.round(day)));
        let is_open = round == open;
        // Not just "isn't the open one": after the clock has been put right,
        // someone can be in a round that is still to come.
        let closed = round
            .zip(open)
            .is_some_and(|(round, open)| round.day < open.day);
        if self.own.0 != user {
            self.own = (user, HashMap::new());
        }
        let mut lists = BTreeMap::new();
        for (name, list) in &app.rules.lists {
            let day = round.filter(|_| list.rounds).map(|round| round.day);
            let written = day.map_or_else(String::new, |day| day.to_string());
            let place = Place {
                app: app.id,
                list: name,
                round: &written,
            };
            let key = (day, name.clone());
            if !self.own.1.contains_key(&key) {
                let own = apps::of_member(self.conn, place, user).await?;
                let own = own.into_iter().map(Arc::new).collect();
                self.own.1.insert(key.clone(), own);
            }
            let mut entries = self.own.1[&key].clone();
            let sees = sees_others(list, closed, !entries.is_empty());
            if !self.shared.contains_key(&key) {
                let shared = self.share(app, place, day, list.shows).await?;
                self.shared.insert(key.clone(), shared);
            }
            let shared = &self.shared[&key];
            if sees {
                entries.extend(
                    shared
                        .newest
                        .iter()
                        .filter(|entry| entry.user_id != user)
                        .cloned(),
                );
            }
            entries.sort_unstable_by_key(|entry| (entry.at, entry.id));
            let facts = v1::AppListFacts {
                count: (sees || list.shows != Shows::Nothing).then_some(shared.count),
                who: (sees || list.shows == Shows::Who).then(|| ids(shared.who.iter())),
                waiting: (list.shows == Shows::Who && list.rounds).then(|| {
                    ids(shared
                        .regulars
                        .iter()
                        .filter(|user| !shared.who.contains(user)))
                }),
            };
            lists.insert(name.clone(), Seen { entries, facts });
        }
        let chat = match round {
            Some(round) if app.rules.chat.is_some() => {
                Box::pin(self.chat(app.id, &round.day.to_string(), user)).await?
            }
            _ => None,
        };
        Ok(View {
            chat,
            round: round.map(|round| wire_round(round, is_open)),
            manager: self.perms.holds(user, None, Permissions::MANAGE_APPS),
            lists,
        })
    }

    /// The chat beside the app, if there is one that `user` may read. The
    /// permission says so, as for everything in the chat.
    async fn chat(
        &mut self,
        app: Id,
        round: &str,
        user: Id,
    ) -> Result<Option<(Id, v1::AppChat)>, db::Error> {
        let Some(id) = channels::app_chat(self.conn, app, round).await? else {
            return Ok(None);
        };
        let reads = self.perms.holds(user, Some(id), Permissions::VIEW_CHANNEL);
        let channel = if reads {
            channels::get(self.conn, id).await?
        } else {
            None
        };
        let Some(channel) = channel else {
            return Ok(None);
        };
        let chat = snapshot::app_chat(self.perms, self.conn, user, &channel).await?;
        Ok(Some((id, chat)))
    }

    async fn share(
        &mut self,
        app: &App,
        place: Place<'_>,
        day: Option<Date>,
        shows: Shows,
    ) -> Result<Shared, db::Error> {
        let adders = apps::adders(self.conn, place).await?;
        let count: i64 = adders.iter().map(|(_, count)| count).sum();
        let mut regulars = Vec::new();
        if let (Shows::Who, Some(day), Some(rounds)) = (shows, day, &app.rules.round) {
            regulars = super::regulars(
                self.conn,
                self.perms,
                app,
                place,
                (rounds, day),
                &self.members,
            )
            .await?;
        }
        let mut room = MAX_VIEW / app.rules.lists.len().max(1);
        let newest = apps::newest(self.conn, place, MAX_ENTRIES)
            .await?
            .into_iter()
            .take_while(|entry| {
                let fits = entry.item.len() <= room;
                room = room.saturating_sub(entry.item.len());
                fits
            })
            .map(Arc::new)
            .collect();
        Ok(Shared {
            newest,
            count: u32::try_from(count).unwrap_or(u32::MAX),
            who: adders.into_iter().map(|(user, _)| user).collect(),
            regulars,
        })
    }
}

fn ids<'a>(users: impl Iterator<Item = &'a Id>) -> v1::AppMembers {
    v1::AppMembers {
        user_ids: users.copied().map(id_to_bytes).collect(),
    }
}

fn wire_round(round: Round, open: bool) -> v1::AppRound {
    v1::AppRound {
        day: round.day.to_string(),
        opens: round.opens,
        closes: round.closes,
        open,
    }
}

impl View {
    fn sent(&self) -> Sent {
        Sent {
            round: self.round.clone(),
            chat: self.chat.as_ref().map(|(id, _)| *id),
            manager: self.manager,
            lists: self
                .lists
                .iter()
                .map(|(name, seen)| {
                    let entries = seen
                        .entries
                        .iter()
                        .map(|entry| (entry.id, entry.version))
                        .collect();
                    let facts = seen.facts.clone();
                    (name.clone(), SentList { entries, facts })
                })
                .collect(),
        }
    }
}

/// What to send to a device that has `before`. Nothing when it has it all.
///
/// Depends on nothing but what this member may see now and what they were
/// already sent.
fn updates(watch_id: u32, before: Option<&Sent>, view: &View) -> Vec<v1::AppUpdate> {
    let day = |round: &Option<v1::AppRound>| round.as_ref().map(|round| round.day.clone());
    // Another round is another set of entries.
    let before = before.filter(|before| day(&before.round) == day(&view.round));
    let reset = before.is_none();
    let first = v1::AppUpdate {
        watch_id,
        reset,
        more: false,
        round: view
            .round
            .clone()
            .filter(|round| before.is_none_or(|before| before.round.as_ref() != Some(round))),
        manager: before
            .is_none_or(|before| before.manager != view.manager)
            .then_some(view.manager),
        lists: Vec::new(),
        chat: view
            .chat
            .as_ref()
            .filter(|(id, _)| before.and_then(|before| before.chat) != Some(*id))
            .map(|(_, chat)| chat.clone()),
    };
    let mut parts = Parts {
        size: 0,
        updates: vec![first],
    };
    let nothing = SentList::default();
    for (name, seen) in &view.lists {
        let had = before
            .and_then(|before| before.lists.get(name))
            .unwrap_or(&nothing);
        if had.facts != seen.facts {
            let facts = seen.facts.clone();
            parts.put(name, facts.encoded_len(), |list| list.facts = Some(facts));
        }
        let now: HashSet<Id> = seen.entries.iter().map(|entry| entry.id).collect();
        let mut removed: Vec<Id> = had
            .entries
            .keys()
            .filter(|id| !now.contains(id))
            .copied()
            .collect();
        removed.sort_unstable();
        for id in removed {
            parts.put(name, 18, |list| list.removed.push(id_to_bytes(id)));
        }
        for entry in &seen.entries {
            if had.entries.get(&entry.id) != Some(&entry.version) {
                let entry = v1::AppEntry {
                    id: id_to_bytes(entry.id),
                    by: id_to_bytes(entry.user_id),
                    at: entry.at,
                    changed: entry.changed,
                    item: entry.item.clone(),
                };
                parts.put(name, entry.encoded_len(), |list| list.entries.push(entry));
            }
        }
    }
    let mut updates = parts.updates;
    let first = &updates[0];
    if !first.reset
        && first.round.is_none()
        && first.manager.is_none()
        && first.chat.is_none()
        && first.lists.is_empty()
    {
        return Vec::new();
    }
    let last = updates.len() - 1;
    for update in &mut updates[..last] {
        update.more = true;
    }
    updates
}

/// Updates that each fit in a frame.
struct Parts {
    size: usize,
    updates: Vec<v1::AppUpdate>,
}

impl Parts {
    fn put(&mut self, name: &str, size: usize, put: impl FnOnce(&mut v1::AppListUpdate)) {
        self.size += size;
        if self.size > FRAME && self.size > size {
            self.size = size;
            let watch_id = self.updates[0].watch_id;
            self.updates.push(v1::AppUpdate {
                watch_id,
                ..v1::AppUpdate::default()
            });
        }
        let Some(update) = self.updates.last_mut() else {
            return;
        };
        if update.lists.last().is_none_or(|list| list.name != name) {
            update.lists.push(v1::AppListUpdate {
                name: name.to_owned(),
                ..v1::AppListUpdate::default()
            });
        }
        if let Some(list) = update.lists.last_mut() {
            put(list);
        }
    }
}
