//! What apps keep (#243, `docs/plan/notes/app-data.md`): the seal, rounds,
//! limits, and updates that carry only what changed. `installing` has how they
//! come and go (#87), and `chat` the chat beside an app.
//!
//! Members here talk to a real server, and cheat by sending what an unchanged
//! Sideband never would.

#[path = "apps/chat.rs"]
mod chat;
mod common;
#[path = "apps/installing.rs"]
mod installing;
#[path = "apps/posts.rs"]
mod posts;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;
use prost::Message;
use serde_json::{Value, json};
use ss_core::{Id, Permissions, Timestamp};
use ss_net::{
    client,
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::{
    v1::{
        self, ErrorCode, app_change::Change, client_envelope::Msg, server_envelope::Msg as Event,
    },
    validate::{id_from_bytes, id_to_bytes},
};
use ss_server::{
    auth,
    connection::Server,
    db::{self, NewInvite, invites},
    handlers::{bots::create_account, delete_account},
};
use tokio::time::timeout;

const DEADLINE: Duration = Duration::from_secs(10);
const DAY: i64 = 24 * 60 * 60 * 1000;
/// 12:00 in Norway on 29 December 2026: a round of Krillion from 06:00.
const NOON: i64 = 1_798_542_000_000;
const TODAY: &str = "2026-12-29";
const TOMORROW: &str = "2026-12-30";

struct World {
    endpoint: Endpoint,
    port: u16,
    pins: Arc<MemoryPinStore>,
    task: tokio::task::JoinHandle<()>,
    server: Arc<Server>,
    pool: Arc<db::Pool>,
    /// What to add to the computer's clock.
    offset: Arc<AtomicI64>,
    owner: Account,
    _dir: tempfile::TempDir,
}

#[derive(Clone)]
struct Account {
    id: Id,
    login: v1::Hello,
    bearer: String,
}

/// A signed-in device and what it has been told about apps.
struct Device {
    _connection: ss_net::Connection,
    stream: common::Stream,
    next: u32,
    me: Id,
    updates: Vec<v1::AppUpdate>,
    ended: BTreeSet<u32>,
    apps: Vec<v1::AppsUpdated>,
    shown: BTreeMap<u32, Shown>,
    /// Everything it is told about messages and channels.
    heard: Vec<Event>,
}

/// What a device shows of one app.
#[derive(Debug, Default, Clone)]
struct Shown {
    round: Option<v1::AppRound>,
    manager: bool,
    lists: BTreeMap<String, ShownList>,
    chat: Option<v1::AppChat>,
}

#[derive(Debug, Default, Clone)]
struct ShownList {
    entries: BTreeMap<Bytes, v1::AppEntry>,
    facts: v1::AppListFacts,
}

impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            db::Pool::open(dir.path().join("socialspeak.db"))
                .await
                .unwrap(),
        );
        let offset = Arc::new(AtomicI64::new(NOON - Timestamp::now().as_millis()));
        let clock = Arc::clone(&offset);
        pool.set_clock(move || {
            Timestamp::from_millis(Timestamp::now().as_millis() + clock.load(Ordering::SeqCst))
        });
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let port = endpoint.local_addr().unwrap().port();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(&ServerId::new("127.0.0.1", port).unwrap(), fingerprint)
            .unwrap();
        let server = Arc::new(Server::open(Arc::clone(&pool)).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        let owner = common::enroll(&pool, port, &common::member("alex", &code, "test")).await;
        let world = Self {
            endpoint,
            port,
            pins,
            task,
            server,
            pool,
            offset,
            owner: Account {
                id: owner.user.id,
                login: login(&owner.resume_token),
                bearer: owner.resume_token,
            },
            _dir: dir,
        };
        // The server reads who the owner is when they sign in.
        world.sign_in(&world.owner).await;
        world
    }

    async fn member(&self, name: &str) -> Account {
        let mut conn = self.pool.write().await;
        invites::insert(
            &mut conn,
            NewInvite {
                id: Id::generate(),
                code: name.into(),
                created_by: self.owner.id,
                max_uses: Some(1),
                expires_at: None,
            },
        )
        .await
        .unwrap();
        drop(conn);
        let hello = common::member(name, name, "test");
        let member = common::enroll(&self.pool, self.port, &hello).await;
        Account {
            id: member.user.id,
            login: login(&member.resume_token),
            bearer: member.resume_token,
        }
    }

    async fn sign_in(&self, account: &Account) -> Device {
        let mut connection = timeout(
            DEADLINE,
            client::connect("127.0.0.1", self.port, self.pins.clone()),
        )
        .await
        .unwrap()
        .unwrap();
        let stream = common::Stream::open(&mut connection).await;
        let mut device = Device {
            _connection: connection,
            stream,
            next: 1,
            me: account.id,
            updates: Vec::new(),
            ended: BTreeSet::new(),
            apps: Vec::new(),
            shown: BTreeMap::new(),
            heard: Vec::new(),
        };
        let hello = device.stream.signed(account.login.clone());
        match device.command(Msg::Hello(hello)).await {
            Event::Welcome(_) => device,
            other => panic!("expected Welcome, got {other:?}"),
        }
    }

    async fn joins(&self, name: &str) -> Device {
        let account = self.member(name).await;
        self.sign_in(&account).await
    }

    async fn install(&self, rules: &Value) -> Id {
        self.server
            .install_app(self.owner.id, installing::file(rules), None, None)
            .await
            .unwrap()
    }

    fn now(&self) -> i64 {
        Timestamp::now().as_millis() + self.offset.load(Ordering::SeqCst)
    }

    fn set_time(&self, now: i64) {
        self.offset
            .store(now - Timestamp::now().as_millis(), Ordering::SeqCst);
    }

    /// Gives `user` one role with `permissions`, and returns it.
    async fn role(&self, admin: &mut Device, user: Id, permissions: Permissions) -> Id {
        let made = admin
            .command(Msg::CreateRole(v1::CreateRole {
                name: format!("Role {}", admin.next),
                color: None,
                permissions: permissions.bits(),
                position: 1,
            }))
            .await;
        let Event::Ack(v1::Ack {
            result: Some(v1::ack::Result::Role(role)),
            ..
        }) = made
        else {
            panic!("expected a role, got {made:?}");
        };
        admin.set_roles(user, vec![role.id.clone()]).await;
        id_from_bytes(&role.id).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test ended");
        self.task.abort();
    }
}

impl Device {
    async fn send(&mut self, msg: Msg) -> u32 {
        let request_id = self.next;
        self.next += 1;
        self.stream
            .send(&v1::ClientEnvelope {
                request_id,
                msg: Some(msg),
            })
            .await
            .unwrap();
        request_id
    }

    /// The next answer or app update. `None` for other events.
    async fn receive(&mut self) -> Option<(u32, Event)> {
        let frame = timeout(DEADLINE, self.stream.recv())
            .await
            .expect("nothing came")
            .unwrap();
        match frame.msg.unwrap() {
            Event::AppUpdate(update) => {
                self.shown
                    .entry(update.watch_id)
                    .or_default()
                    .apply(update.clone());
                self.updates.push(update);
                None
            }
            Event::AppWatchEnded(ended) => {
                self.ended.insert(ended.watch_id);
                None
            }
            Event::AppsUpdated(updated) => {
                self.apps.push(updated);
                None
            }
            msg if frame.request_id != 0 => Some((frame.request_id, msg)),
            msg => {
                self.heard.push(msg);
                None
            }
        }
    }

    async fn command(&mut self, msg: Msg) -> Event {
        let request_id = self.send(msg).await;
        loop {
            if let Some((answered, msg)) = self.receive().await
                && answered == request_id
            {
                return msg;
            }
        }
    }

    async fn set_roles(&mut self, user: Id, role_ids: Vec<Bytes>) {
        let done = self
            .command(Msg::SetUserRoles(v1::SetUserRoles {
                user_id: id_to_bytes(user),
                role_ids,
                expected: None,
            }))
            .await;
        assert!(matches!(done, Event::Ack(_)), "{done:?}");
    }

    async fn watch(&mut self, app: Id, watch_id: u32, round: Option<&str>) -> Option<ErrorCode> {
        let before = self.updates.len();
        let answer = self
            .command(Msg::WatchApp(v1::WatchApp {
                app_id: id_to_bytes(app),
                watch_id,
                round: round.map(str::to_owned),
            }))
            .await;
        if let Event::Error(error) = answer {
            return Some(error.code());
        }
        while !self.updates[before..]
            .iter()
            .any(|update| update.watch_id == watch_id && !update.more)
        {
            assert!(self.receive().await.is_none());
        }
        None
    }

    async fn change(
        &mut self,
        app: Id,
        round: Option<&str>,
        changes: Vec<Change>,
    ) -> Result<(), v1::Error> {
        self.manage(Msg::ChangeApp(changing(app, round, changes)))
            .await
    }

    /// A command that only succeeds or fails.
    async fn manage(&mut self, command: Msg) -> Result<(), v1::Error> {
        match self.command(command).await {
            Event::Ack(_) => Ok(()),
            Event::Error(error) => Err(error),
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    /// Adds one entry and returns its id.
    async fn add(
        &mut self,
        app: Id,
        round: Option<&str>,
        list: &str,
        item: &Value,
    ) -> Result<Bytes, v1::Error> {
        let id = random();
        self.change(app, round, vec![add(list, &id, item)]).await?;
        Ok(id)
    }

    /// Reads until `there` is true of what watch 1 shows.
    async fn until(&mut self, there: impl Fn(&Shown) -> bool) {
        while !self.shown.get(&1).is_some_and(&there) {
            self.receive().await;
        }
    }

    fn list(&self, name: &str) -> &ShownList {
        &self.shown[&1].lists[name]
    }
}

impl Shown {
    fn apply(&mut self, update: v1::AppUpdate) {
        if update.reset {
            *self = Self::default();
        }
        if update.round.is_some() {
            self.round = update.round;
        }
        self.manager = update.manager.unwrap_or(self.manager);
        if update.chat.is_some() {
            self.chat = update.chat;
        }
        for list in update.lists {
            let shown = self.lists.entry(list.name).or_default();
            for id in list.removed {
                assert!(shown.entries.remove(&id).is_some(), "removed twice");
            }
            for entry in list.entries {
                shown.entries.insert(entry.id.clone(), entry);
            }
            if let Some(facts) = list.facts {
                shown.facts = facts;
            }
        }
    }

    fn count(&self, list: &str) -> usize {
        self.lists.get(list).map_or(0, |list| list.entries.len())
    }

    fn day(&self) -> &str {
        self.round.as_ref().map_or("", |round| &round.day)
    }
}

fn who(members: Option<&v1::AppMembers>) -> Option<BTreeSet<Id>> {
    members.map(|members| {
        let ids: Vec<Id> = members
            .user_ids
            .iter()
            .map(|id| id_from_bytes(id).unwrap())
            .collect();
        // An order of its own would tell who came first.
        assert!(ids.is_sorted());
        ids.into_iter().collect()
    })
}

/// Signs in with a saved session, which has no limit on how often.
fn remove_app(app: Id) -> Msg {
    Msg::RemoveApp(v1::RemoveApp {
        app_id: id_to_bytes(app),
    })
}

fn login(token: &str) -> v1::Hello {
    v1::Hello {
        auth: Some(v1::hello::Auth::SessionToken(token.to_owned())),
        ..common::member("", "", "desk")
    }
}

/// 16 bytes with no time in them. Halves of two ids are random, and the bit
/// on top puts the time they seem to have far from now.
fn random() -> Bytes {
    let (one, two) = (Id::generate().as_bytes(), Id::generate().as_bytes());
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&one[8..]);
    bytes[8..].copy_from_slice(&two[8..]);
    bytes[0] |= 0x80;
    Bytes::copy_from_slice(&bytes)
}

fn text(id: &Bytes) -> String {
    id_from_bytes(id).unwrap().to_string()
}

fn changing(app: Id, round: Option<&str>, changes: Vec<Change>) -> v1::ChangeApp {
    v1::ChangeApp {
        app_id: id_to_bytes(app),
        round: round.map(str::to_owned),
        changes: changes
            .into_iter()
            .map(|change| v1::AppChange {
                change: Some(change),
            })
            .collect(),
    }
}

fn add(list: &str, id: &Bytes, item: &Value) -> Change {
    Change::Add(v1::AppAdd {
        list: list.into(),
        id: id.clone(),
        item: item.to_string(),
    })
}

fn edit(list: &str, id: &Bytes, to: &Value) -> Change {
    Change::Edit(v1::AppEdit {
        list: list.into(),
        id: id.clone(),
        to: to.to_string(),
    })
}

fn remove(list: &str, id: &Bytes) -> Change {
    Change::Remove(v1::AppRemove {
        list: list.into(),
        id: id.clone(),
    })
}

/// Rules with one list or more, with a round each day at New York's midnight.
fn daily(data: &Value) -> Value {
    json!({
        "format": 1, "name": "Daily",
        "round": { "every": "day", "at": "00:00", "in": "America/New_York" },
        "data": data,
    })
}

fn krillion() -> Value {
    daily(&json!({ "dives": {
        "list": { "score": { "number": "Score", "min": 0, "max": 700 } },
        "each": 1, "see": "added", "shows": "who", "change": "owner",
    } }))
}

fn dive(score: u32) -> Value {
    json!({ "score": score })
}

fn code(result: Result<impl std::fmt::Debug, v1::Error>) -> ErrorCode {
    result.expect_err("it should be refused").code()
}

#[tokio::test]
async fn a_day_of_krillion() {
    let world = World::new().await;
    let app = world.install(&krillion()).await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    for device in [&mut alex, &mut mina, &mut owen] {
        assert_eq!(device.watch(app, 1, None).await, None);
        assert_eq!(device.shown[&1].day(), TODAY);
        assert_eq!(device.list("dives").facts.count, Some(0));
    }
    assert!(alex.shown[&1].manager && !mina.shown[&1].manager);

    // Everyone learns that Mina has dived, and nobody how it went. Alex is
    // the server's owner.
    let hers = mina
        .add(app, Some(TODAY), "dives", &dive(612))
        .await
        .unwrap();
    for device in [&mut alex, &mut owen] {
        device
            .until(|shown| shown.lists["dives"].facts.count == Some(1))
            .await;
        let dives = device.list("dives");
        assert!(dives.entries.is_empty());
        assert_eq!(who(dives.facts.who.as_ref()), Some([mina.me].into()));
    }
    // Asking for the entry by its id, had they guessed it, tells nothing.
    let peek = vec![edit("dives", &hers, &dive(0))];
    let hidden = alex.change(app, Some(TODAY), peek).await.unwrap_err();
    let peek = vec![edit("dives", &random(), &dive(0))];
    let missing = alex.change(app, Some(TODAY), peek).await.unwrap_err();
    assert_eq!(
        (hidden.code, hidden.message),
        (missing.code, missing.message)
    );

    // Owen adds his, sees hers, and fixes his own with a mark.
    let his = owen.add(app, Some(TODAY), "dives", &dive(1)).await.unwrap();
    owen.until(|shown| shown.count("dives") == 2).await;
    let entry = &owen.list("dives").entries[&hers];
    assert_eq!(
        (entry.item.as_str(), entry.changed),
        (r#"{"score":612}"#, None)
    );
    mina.until(|shown| shown.count("dives") == 2).await;
    owen.change(app, Some(TODAY), vec![edit("dives", &his, &dive(540))])
        .await
        .unwrap();
    mina.until(|shown| shown.lists["dives"].entries[&his].changed.is_some())
        .await;
    assert_eq!(mina.list("dives").entries[&his].item, r#"{"score":540}"#);
    assert_eq!(alex.shown[&1].count("dives"), 0);

    // The next round starts by itself, and the old one opens for everyone.
    alex.watch(app, 2, Some(TODAY)).await;
    world.set_time(alex.shown[&1].round.as_ref().unwrap().closes - 500);
    alex.watch(app, 3, None).await;
    alex.until(|shown| shown.day() == TOMORROW).await;
    while alex.shown[&2].count("dives") < 2 {
        alex.receive().await;
    }
    assert!(!alex.shown[&2].round.as_ref().unwrap().open);
    // Those who took part and haven't yet are waited for. Alex isn't.
    let dives = alex.list("dives");
    assert_eq!(who(dives.facts.who.as_ref()), Some([].into()));
    assert_eq!(
        who(dives.facts.waiting.as_ref()),
        Some([mina.me, owen.me].into())
    );

    // The old round is finished: nothing is added, fixed or removed.
    for round in [TODAY, TOMORROW] {
        let fix = vec![edit("dives", &hers, &dive(700))];
        assert_eq!(
            code(mina.change(app, Some(round), fix).await),
            ErrorCode::Conflict
        );
    }
    let late = alex.add(app, Some(TODAY), "dives", &dive(3)).await;
    assert_eq!(code(late), ErrorCode::Conflict);
    alex.add(app, Some(TOMORROW), "dives", &dive(3))
        .await
        .unwrap();
}

#[tokio::test]
async fn what_is_hidden_changes_nothing_that_is_sent() {
    // Two apps with the same rules, where only what is hidden differs. Every
    // byte that others get about them must be the same.
    let rules = daily(&json!({
        "closed": { "list": { "a": { "text": "A", "max": 2000 } }, "see": "closed", "change": "owner" },
        "added": { "list": { "a": { "text": "A" } }, "see": "added", "each": 1, "change": "owner" },
        "own": {
            "list": { "a": { "text": "A" } }, "see": "owner", "change": "owner", "lasts": "always",
        },
        "counted": {
            "list": { "a": { "text": "A" }, "of": { "entry": "Of", "list": "open", "optional": true } },
            "see": "closed", "shows": "count", "change": "owner",
        },
        "open": { "list": { "a": { "text": "A" } }, "see": "everyone" },
    }));
    let world = World::new().await;
    let (busy, quiet) = (world.install(&rules).await, world.install(&rules).await);
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let moderator = world.member("noah").await;
    let everything = Permissions::all() - Permissions::ADMINISTRATOR;
    let _ = world.role(&mut alex, moderator.id, everything).await;
    let owen = world.member("owen").await;

    let mut watching = Vec::new();
    for account in [&world.owner, &moderator, &owen] {
        let mut pair = Vec::new();
        for app in [busy, quiet] {
            let mut device = world.sign_in(account).await;
            device.watch(app, 1, None).await;
            pair.push(device);
        }
        watching.push(pair);
    }

    // The same visible entry in both, with the same id and at the same time.
    let round = Some(TODAY);
    let seen = random();
    let now = world.now();
    world.pool.set_clock(move || Timestamp::from_millis(now));
    for app in [busy, quiet] {
        let changes = vec![add("open", &seen, &json!({ "a": "hello" }))];
        mina.change(app, round, changes).await.unwrap();
    }
    // In one app Mina fills everything that is hidden, points at the visible
    // entry and fixes it all. In the other she adds the one that is counted.
    for list in ["closed", "added", "own"] {
        let long = json!({ "a": "x".repeat(if list == "closed" { 2000 } else { 100 }) });
        let id = mina.add(busy, round, list, &long).await.unwrap();
        let fix = vec![edit(list, &id, &json!({ "a": "y" }))];
        mina.change(busy, round, fix).await.unwrap();
    }
    let points = json!({ "a": "x".repeat(150), "of": text(&seen) });
    let secret = mina.add(busy, round, "counted", &points).await.unwrap();
    mina.add(quiet, round, "counted", &json!({ "a": "z" }))
        .await
        .unwrap();
    let fix = vec![edit(
        "counted",
        &secret,
        &json!({ "a": "" , "of": text(&seen) }),
    )];
    assert_eq!(
        code(mina.change(busy, round, fix).await),
        ErrorCode::Invalid
    );
    // Removing what a secret points at is the same for everyone else.
    for app in [busy, quiet] {
        mina.change(app, round, vec![remove("open", &seen)])
            .await
            .unwrap();
    }

    for pair in &mut watching {
        let mut sent = Vec::new();
        for device in pair {
            device
                .until(|shown| {
                    shown.lists["counted"].facts.count == Some(1) && shown.count("open") == 0
                })
                .await;
            // A last visible change, so anything sent before it has come.
            let shown = &device.shown[&1];
            for list in ["closed", "added", "own", "counted"] {
                let counted = (list == "counted").then_some(1);
                let list = shown.lists.get(list).cloned().unwrap_or_default();
                assert!(list.entries.is_empty());
                assert_eq!((list.facts.count, list.facts.who), (counted, None));
            }
            // Which updates were sent together depends on how fast the
            // server was, so compare what they add up to.
            sent.push(merged(&device.updates));
        }
        assert_eq!(sent[0], sent[1]);
    }
    // Mina sees her own.
    mina.watch(busy, 1, None).await;
    for list in ["closed", "added", "own", "counted"] {
        assert_eq!(mina.shown[&1].count(list), 1, "{list}");
    }
    let secret = &mina.list("counted").entries[&secret];
    let item: Value = serde_json::from_str(&secret.item).unwrap();
    assert_eq!(item["of"], Value::Null);
    assert_eq!(secret.changed, None);
}

/// Every different list update, whatever it was sent together with.
fn merged(updates: &[v1::AppUpdate]) -> BTreeSet<Vec<u8>> {
    let mut parts = BTreeSet::new();
    for update in updates {
        for list in &update.lists {
            for entry in &list.entries {
                parts.insert(entry.encode_to_vec());
            }
            if let Some(facts) = &list.facts {
                parts.insert(facts.encode_to_vec());
            }
        }
        let rest = v1::AppUpdate {
            lists: Vec::new(),
            reset: false,
            ..update.clone()
        };
        parts.insert(rest.encode_to_vec());
    }
    parts
}

#[tokio::test]
async fn a_hidden_change_sends_nothing_at_all() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({
            "guesses": { "list": { "a": { "text": "A" } }, "see": "closed" },
            "open": { "list": { "a": { "text": "A" } }, "see": "everyone" },
        })))
        .await;
    let mut mina = world.joins("mina").await;
    let mut alex = world.sign_in(&world.owner).await;
    alex.watch(app, 1, None).await;
    let before = alex.updates.len();
    for text in ["one", "two", "three"] {
        mina.add(app, Some(TODAY), "guesses", &json!({ "a": text }))
            .await
            .unwrap();
        // Long enough for the server to look and find nothing to send.
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    mina.add(app, Some(TODAY), "open", &json!({ "a": "hello" }))
        .await
        .unwrap();
    alex.until(|shown| shown.count("open") == 1).await;
    // One update, with that entry and the count of that list.
    let [update] = &alex.updates[before..] else {
        panic!("{:?}", &alex.updates[before..]);
    };
    let [list] = &update.lists[..] else {
        panic!("{update:?}");
    };
    assert_eq!((list.name.as_str(), list.entries.len()), ("open", 1));
    assert!(update.round.is_none() && update.manager.is_none() && !update.reset);
}

#[tokio::test]
async fn a_thousand_guesses_racing_with_the_close_reveal_nothing_early() {
    const MEMBERS: usize = 10;
    const EACH: usize = 100;
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({ "guesses": {
            "list": { "a": { "text": "A" } }, "see": "closed", "shows": "count", "each": 1000,
        } })))
        .await;
    let mut alex = world.sign_in(&world.owner).await;
    alex.watch(app, 1, Some(TODAY)).await;
    let mut guessing = Vec::new();
    for member in 0..MEMBERS {
        guessing.push(world.joins(&format!("member{member}")).await);
    }
    // The round closes while they send. The watcher starts again, so its
    // timer knows the new time.
    let closes = alex.shown[&1].round.as_ref().unwrap().closes;
    world.set_time(closes - 150);
    alex.watch(app, 1, Some(TODAY)).await;

    let tasks: Vec<_> = guessing
        .into_iter()
        .map(|mut device| {
            tokio::spawn(async move {
                let mut sent = BTreeMap::new();
                for guess in 0..EACH {
                    let id = random();
                    let change = add("guesses", &id, &json!({ "a": format!("{guess}") }));
                    let request = device
                        .send(Msg::ChangeApp(changing(app, Some(TODAY), vec![change])))
                        .await;
                    sent.insert(request, id);
                }
                let (mut saved, mut late) = (BTreeSet::new(), 0);
                while !sent.is_empty() {
                    let Some((request, answer)) = device.receive().await else {
                        continue;
                    };
                    let id = sent.remove(&request).unwrap();
                    match answer {
                        Event::Ack(_) => {
                            saved.insert(id);
                        }
                        Event::Error(error) => {
                            assert_eq!(error.code(), ErrorCode::Conflict, "{error:?}");
                            late += 1;
                        }
                        other => panic!("{other:?}"),
                    }
                }
                (saved, late)
            })
        })
        .collect();

    // Not one guess before the round says it has closed.
    while alex.shown[&1].round.as_ref().unwrap().open {
        assert_eq!(alex.shown[&1].count("guesses"), 0);
        alex.receive().await;
    }
    let (mut saved, mut late) = (BTreeSet::new(), 0);
    for task in tasks {
        let (some, refused) = task.await.unwrap();
        saved.extend(some);
        late += refused;
    }
    assert_eq!(saved.len() + late, MEMBERS * EACH);
    // Both happened, or this tested no race.
    assert!(!saved.is_empty() && late > 0, "{} and {late}", saved.len());
    // Exactly those that were told they were saved are there. A view gets the
    // newest 500 of them, and the count is of all.
    let total = saved.len();
    alex.until(|shown| {
        shown.lists["guesses"].facts.count == u32::try_from(total).ok()
            && shown.count("guesses") == total.min(500)
    })
    .await;
    assert!(
        alex.list("guesses")
            .entries
            .keys()
            .all(|id| saved.contains(id))
    );
    alex.watch(app, 2, None).await;
    assert_eq!(alex.shown[&2].lists["guesses"].facts.count, Some(0));
}

#[tokio::test]
async fn a_server_that_slept_opens_the_round_on_the_first_read() {
    let world = World::new().await;
    let app = world.install(&krillion()).await;
    let mut mina = world.joins("mina").await;
    let mut alex = world.sign_in(&world.owner).await;
    mina.add(app, Some(TODAY), "dives", &dive(612))
        .await
        .unwrap();
    // Nobody watched, so nothing woke up at the close.
    world.set_time(NOON + 3 * DAY);
    let late = mina.add(app, Some(TODAY), "dives", &dive(1)).await;
    assert_eq!(code(late), ErrorCode::Conflict);
    alex.watch(app, 1, Some(TODAY)).await;
    assert_eq!(alex.shown[&1].count("dives"), 1);
    // A round nobody took part in is there, and empty.
    alex.watch(app, 1, Some("2026-12-31")).await;
    assert_eq!(alex.shown[&1].count("dives"), 0);
    assert_eq!(alex.shown[&1].day(), "2026-12-31");
    for wrong in ["2027-01-02", "2026-13-01", "today", ""] {
        assert_eq!(
            alex.watch(app, 1, Some(wrong)).await,
            Some(ErrorCode::NotFound),
            "{wrong}"
        );
    }
    // The clock goes back over a close. What has opened stays open, and
    // nobody adds to it now that they have seen it.
    alex.watch(app, 1, None).await;
    let closes = alex.shown[&1].round.as_ref().unwrap().closes;
    let day = alex.shown[&1].day().to_owned();
    mina.add(app, Some(&day), "dives", &dive(5)).await.unwrap();
    world.set_time(closes + 1000);
    alex.watch(app, 1, Some(&day)).await;
    assert_eq!(alex.shown[&1].count("dives"), 1);
    world.set_time(closes - 1000);
    alex.watch(app, 1, Some(&day)).await;
    assert_eq!(alex.shown[&1].count("dives"), 1);
    let late = alex.add(app, Some(&day), "dives", &dive(1)).await;
    assert_eq!(code(late), ErrorCode::Conflict);
}

#[tokio::test]
async fn two_devices_at_once_get_one_place_and_sending_twice_makes_one() {
    let world = World::new().await;
    let app = world.install(&krillion()).await;
    let mina = world.member("mina").await;
    let (mut phone, mut desk) = (world.sign_in(&mina).await, world.sign_in(&mina).await);
    let score = dive(612);
    let (one, two) = tokio::join!(
        phone.add(app, Some(TODAY), "dives", &score),
        desk.add(app, Some(TODAY), "dives", &score),
    );
    let (id, other) = match (one, two) {
        (Ok(id), Err(error)) | (Err(error), Ok(id)) => (id, error),
        both => panic!("one should be refused: {both:?}"),
    };
    assert_eq!(other.message, "you have already added yours");
    // The same command again is fine, also after the round has closed.
    let again = vec![add("dives", &id, &dive(700))];
    phone.change(app, Some(TODAY), again.clone()).await.unwrap();
    world.set_time(NOON + DAY);
    phone.change(app, Some(TODAY), again).await.unwrap();
    phone.watch(app, 1, Some(TODAY)).await;
    let entries: Vec<_> = phone.list("dives").entries.values().collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].item, r#"{"score":612}"#);
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one list of ways to cheat")]
async fn cheating_is_refused_and_saves_nothing() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({
            "films": { "list": { "title": { "text": "Title" } }, "see": "everyone",
                       "change": { "title": "manager" }, "each": 2 },
            "votes": { "list": { "film": { "entry": "Film", "list": "films" },
                                 "stars": { "number": "Stars", "min": 1, "max": 5 } },
                       "see": "everyone", "once": "film", "change": "owner" },
            "picks": { "list": { "a": { "text": "A" } }, "see": "closed" },
            "likes": { "list": { "pick": { "entry": "Pick", "list": "picks" } }, "see": "everyone",
                       "lasts": "always" },
            "notes": { "list": { "a": { "text": "A" }, "who": { "person": "Who", "optional": true } },
                       "see": "everyone", "add": "manager", "remove": "nobody", "lasts": "always" },
        })))
        .await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let round = Some(TODAY);
    let film = mina
        .add(app, round, "films", &json!({ "title": "Alien" }))
        .await
        .unwrap();
    let vote = json!({ "film": text(&film), "stars": 5 });
    let hers = mina.add(app, round, "votes", &vote).await.unwrap();
    let pick = mina
        .add(app, round, "picks", &json!({ "a": "secret" }))
        .await
        .unwrap();
    let note = alex
        .add(app, None, "notes", &json!({ "a": "Hi" }))
        .await
        .unwrap();
    owen.watch(app, 1, None).await;
    let before = owen.shown[&1].clone();

    let (one_star, id) = (json!({ "stars": 1 }), random());
    let yesterday = Some("2026-12-28");
    for (says, round, changes) in [
        (
            "another's vote",
            round,
            vec![edit("votes", &hers, &one_star)],
        ),
        ("another's film", round, vec![remove("films", &film)]),
        (
            "a field that is a manager's",
            round,
            vec![edit("films", &film, &json!({ "title": "X" }))],
        ),
        (
            "an entry through another list",
            round,
            vec![remove("votes", &film)],
        ),
        ("a secret", round, vec![remove("picks", &pick)]),
        (
            "an earlier round",
            yesterday,
            vec![add("films", &id, &json!({ "title": "X" }))],
        ),
        (
            "a later round",
            Some(TOMORROW),
            vec![add("films", &id, &json!({ "title": "X" }))],
        ),
        (
            "no round",
            None,
            vec![add("films", &id, &json!({ "title": "X" }))],
        ),
        (
            "only for managers",
            None,
            vec![add("notes", &id, &json!({ "a": "X" }))],
        ),
        (
            "no such list",
            round,
            vec![add("other", &id, &json!({ "a": "X" }))],
        ),
        (
            "no such field",
            round,
            vec![add("films", &id, &json!({ "title": "X", "by": "me" }))],
        ),
        (
            "not an object",
            round,
            vec![add("films", &id, &json!(["X"]))],
        ),
        (
            "pointing at a secret",
            round,
            vec![add("likes", &id, &json!({ "pick": text(&pick) }))],
        ),
        (
            "pointing at another list",
            round,
            vec![add(
                "votes",
                &id,
                &json!({ "film": text(&hers), "stars": 1 }),
            )],
        ),
        (
            "an id with the time in it",
            round,
            vec![add(
                "films",
                &id_to_bytes(Id::first_at(Timestamp::from_millis(world.now()))),
                &json!({ "title": "X" }),
            )],
        ),
        (
            "an id that is taken",
            round,
            vec![add("films", &hers, &json!({ "title": "X" }))],
        ),
        (
            "the same id twice",
            round,
            vec![
                add("films", &id, &json!({ "title": "X" })),
                add("films", &id, &json!({ "title": "Y" })),
            ],
        ),
        (
            "one of three",
            round,
            vec![
                add("films", &random(), &json!({ "title": "X" })),
                add("films", &random(), &json!({ "title": "Y" })),
                add("films", &random(), &json!({ "title": "Z" })),
            ],
        ),
        (
            "the same film twice",
            round,
            vec![
                add("votes", &random(), &vote),
                add("votes", &random(), &vote),
            ],
        ),
        ("nothing", round, vec![]),
        ("too much", round, vec![remove("films", &film); 51]),
    ] {
        assert!(owen.change(app, round, changes).await.is_err(), "{says}");
    }
    // Not for the server's owner either: nothing sealed is removed, `nobody`
    // is nobody, and a manager can't rewrite what another member said.
    for (says, change) in [
        ("a secret", remove("picks", &pick)),
        ("a note", remove("notes", &note)),
        ("a vote", edit("votes", &hers, &one_star)),
    ] {
        assert!(
            alex.change(app, round, vec![change]).await.is_err(),
            "{says}"
        );
    }
    let secret = vec![remove("picks", &pick)];
    assert_eq!(
        code(mina.change(app, round, secret).await),
        ErrorCode::Forbidden
    );
    // Pointing at a member works for members only.
    for (who, fits) in [(mina.me, true), (Id::generate(), false)] {
        let item = json!({ "a": "To", "who": who.to_string() });
        assert_eq!(alex.add(app, None, "notes", &item).await.is_ok(), fits);
    }

    // Nothing of all that was saved, except the note.
    owen.watch(app, 1, None).await;
    let after = &owen.shown[&1];
    assert_eq!(after.count("notes"), 2);
    for list in ["films", "votes", "picks", "likes"] {
        let entries = |shown: &Shown| shown.lists.get(list).map(|list| list.entries.clone());
        assert_eq!(entries(after), entries(&before), "{list}");
    }

    // A manager may fix the title and remove a film. Votes for it then point
    // at nothing, and aren't marked as changed.
    owen.add(
        app,
        round,
        "votes",
        &json!({ "film": text(&film), "stars": 2 }),
    )
    .await
    .unwrap();
    let fix = vec![edit("films", &film, &json!({ "title": "Aliens" }))];
    alex.change(app, round, fix).await.unwrap();
    alex.change(app, round, vec![remove("films", &film)])
        .await
        .unwrap();
    owen.until(|shown| {
        shown.count("films") == 0
            && shown.count("votes") == 2
            && shown.lists["votes"]
                .entries
                .values()
                .all(|vote| vote.item.contains(r#""film":null"#) && vote.changed.is_none())
    })
    .await;
    // The rest of such a vote can still be fixed.
    let fix = vec![edit("votes", &hers, &json!({ "stars": 3 }))];
    mina.change(app, round, fix).await.unwrap();
}

#[tokio::test]
async fn an_app_for_some_roles_isnt_there_for_others() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let role = world.role(&mut alex, mina.me, Permissions::empty()).await;
    let app = world
        .server
        .install_app(
            world.owner.id,
            installing::file(&krillion()),
            Some(vec![role]),
            None,
        )
        .await
        .unwrap();
    // Also not for the one who installed it. It answers like no app at all.
    assert_eq!(alex.watch(app, 1, None).await, Some(ErrorCode::NotFound));
    let unknown = alex.watch(Id::generate(), 1, None).await;
    assert_eq!(unknown, Some(ErrorCode::NotFound));
    assert_eq!(
        code(alex.add(app, Some(TODAY), "dives", &dive(1)).await),
        ErrorCode::NotFound
    );
    assert_eq!(mina.watch(app, 1, None).await, None);
    assert!(!mina.shown[&1].manager);

    // Rights that change are told at once: a manager first, then nothing.
    let manager = world
        .role(&mut alex, mina.me, Permissions::MANAGE_APPS)
        .await;
    while mina.ended.is_empty() {
        mina.receive().await;
    }
    alex.set_roles(mina.me, vec![id_to_bytes(role), id_to_bytes(manager)])
        .await;
    assert_eq!(mina.watch(app, 1, None).await, None);
    assert!(mina.shown[&1].manager);

    // Without the last role it is for nobody, not for everyone.
    let gone = alex
        .command(Msg::DeleteRole(v1::DeleteRole {
            role_id: id_to_bytes(role),
        }))
        .await;
    assert!(matches!(gone, Event::Ack(_)), "{gone:?}");
    assert_eq!(mina.watch(app, 1, None).await, Some(ErrorCode::NotFound));

    // Only someone who manages apps installs and removes them.
    let owen = world.member("owen").await;
    for user in [owen.id, mina.me] {
        let may = user == mina.me;
        let file = installing::file(&krillion());
        let installed = world.server.install_app(user, file, None, None).await;
        assert_eq!(installed.is_ok(), may);
    }
    let mut owen = world.sign_in(&owen).await;
    assert_eq!(
        code(owen.manage(remove_app(app)).await),
        ErrorCode::Forbidden
    );
    let other = world.install(&krillion()).await;
    mina.watch(other, 7, None).await;
    mina.manage(remove_app(other)).await.unwrap();
    while !mina.ended.contains(&7) {
        mina.receive().await;
    }
}

#[tokio::test]
async fn someone_in_a_timeout_can_look_but_not_take_part() {
    let world = World::new().await;
    let app = world.install(&krillion()).await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    for (seconds, may) in [(600, false), (0, true)] {
        let done = alex
            .command(Msg::SetMemberTimeout(v1::SetMemberTimeout {
                user_id: id_to_bytes(mina.me),
                duration_seconds: seconds,
                reason: String::new(),
            }))
            .await;
        assert!(matches!(done, Event::Ack(_)), "{done:?}");
        assert_eq!(mina.watch(app, 1, None).await, None);
        let added = mina.add(app, Some(TODAY), "dives", &dive(1)).await;
        assert_eq!(added.is_ok(), may, "{added:?}");
    }
}

#[tokio::test]
async fn nothing_visible_points_at_something_sealed() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({
            "picks": { "list": { "a": { "text": "A" } }, "see": "closed" },
            "best": { "list": { "pick": { "entry": "Pick", "list": "picks" } },
                      "see": "everyone", "lasts": "always" },
        })))
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let pick = mina
        .add(app, Some(TODAY), "picks", &json!({ "a": "secret" }))
        .await
        .unwrap();
    // Everyone would learn from it that she has a pick, also when it's her.
    let best = json!({ "pick": text(&pick) });
    let hers = mina.add(app, None, "best", &best).await.unwrap_err();
    assert_eq!(hers.message, "Pick: is still sealed");
    // To others it isn't there, like one that never was.
    let hidden = owen.add(app, None, "best", &best).await.unwrap_err();
    let missing = json!({ "pick": text(&random()) });
    let missing = owen.add(app, None, "best", &missing).await.unwrap_err();
    assert_eq!(hidden.message, "Pick: isn't there");
    assert_eq!(
        (hidden.code, hidden.message),
        (missing.code, missing.message)
    );
    world.set_time(NOON + DAY);
    owen.add(app, None, "best", &best).await.unwrap();
}

#[tokio::test]
async fn looking_in_a_command_that_is_then_refused_shows_nothing() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({ "dives": {
            "list": { "score": { "number": "Score" }, "note": { "text": "Note", "optional": true } },
            "each": 1, "see": "added", "change": { "score": "owner", "note": "anyone" },
        } })))
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let hers = mina
        .add(app, Some(TODAY), "dives", &dive(612))
        .await
        .unwrap();
    // Owen adds and looks at once, and the command as a whole is refused.
    let mut said = Vec::new();
    for id in [&hers, &random()] {
        for to in [json!({ "score": 1 }), json!({ "note": "Hi" })] {
            let changes = vec![add("dives", &random(), &dive(1)), edit("dives", id, &to)];
            let error = owen.change(app, Some(TODAY), changes).await.unwrap_err();
            said.push((error.code, error.message));
        }
    }
    said.dedup();
    assert_eq!(said.len(), 1, "{said:?}");
    // Once his is saved, he may.
    owen.add(app, Some(TODAY), "dives", &dive(1)).await.unwrap();
    let note = vec![edit("dives", &hers, &json!({ "note": "Wow" }))];
    owen.change(app, Some(TODAY), note).await.unwrap();
}

#[tokio::test]
async fn a_round_to_come_stays_sealed_when_the_clock_is_put_right() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({ "guesses": {
            "list": { "a": { "text": "A" } }, "see": "closed",
        } })))
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    world.set_time(NOON + DAY);
    let guess = json!({ "a": "secret" });
    let id = mina
        .add(app, Some(TOMORROW), "guesses", &guess)
        .await
        .unwrap();
    owen.watch(app, 1, Some(TOMORROW)).await;
    world.set_time(NOON);
    // Any change makes the server look again.
    mina.add(app, Some(TODAY), "guesses", &guess).await.unwrap();
    owen.until(|shown| !shown.round.as_ref().unwrap().open)
        .await;
    assert_eq!(owen.shown[&1].count("guesses"), 0);
    let peek = vec![remove("guesses", &id)];
    let peek = owen.change(app, Some(TOMORROW), peek).await;
    assert_eq!(code(peek), ErrorCode::NotFound);
}

#[tokio::test]
async fn nobody_fills_another_members_part() {
    let world = World::new().await;
    let app = world
        .install(&json!({ "format": 1, "name": "Notes", "data": { "notes": {
            "list": { "rows": { "rows": "Rows", "of": { "a": { "text": "A", "max": 2000 } } } },
            "see": "everyone", "change": "anyone", "each": 1000,
        } } }))
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let rows = |count: usize| json!({ "rows": vec![json!({ "a": "a".repeat(2000) }); count] });
    let mut ids = Vec::new();
    for _ in 0..7 {
        let some: Vec<_> = (0..50).map(|_| random()).collect();
        let changes = some.iter().map(|id| add("notes", id, &rows(1))).collect();
        mina.change(app, None, changes).await.unwrap();
        ids.extend(some);
    }
    let mut full = None;
    for some in ids.chunks(50) {
        let changes = some.iter().map(|id| edit("notes", id, &rows(8))).collect();
        if let Err(error) = owen.change(app, None, changes).await {
            full = Some(error.code());
        }
    }
    assert_eq!(full, Some(ErrorCode::Conflict));
    // Hers still work, and what makes it smaller always does.
    let smaller = vec![edit("notes", &ids[0], &rows(1)), remove("notes", &ids[1])];
    mina.change(app, None, smaller).await.unwrap();
    owen.add(app, None, "notes", &rows(8)).await.unwrap();
}

#[tokio::test]
async fn a_device_that_doesnt_read_gets_one_update_and_not_a_queue() {
    let world = World::new().await;
    let app = world
        .install(
            &json!({ "format": 1, "name": "Quotes", "data": { "quotes": {
            "list": { "words": { "text": "Words", "max": 2000 } }, "see": "everyone", "each": 1000,
        } } }),
        )
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let words = json!({ "words": "a".repeat(2000) });
    for _ in 0..10 {
        let changes = (0..50).map(|_| add("quotes", &random(), &words)).collect();
        mina.change(app, None, changes).await.unwrap();
    }
    // A megabyte each time, and he reads none of it.
    for _ in 0..90 {
        owen.send(Msg::WatchApp(v1::WatchApp {
            app_id: id_to_bytes(app),
            watch_id: 1,
            round: None,
        }))
        .await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let last = mina
        .add(app, None, "quotes", &json!({ "words": "Last" }))
        .await
        .unwrap();
    owen.until(|shown| {
        shown
            .lists
            .get("quotes")
            .is_some_and(|list| list.entries.contains_key(&last))
    })
    .await;
    let sent = owen.updates.iter().filter(|update| update.reset).count();
    assert!(sent < 30, "sent all of it {sent} times");
    assert_eq!(owen.shown[&1].count("quotes"), 500);
}

#[tokio::test]
async fn a_round_that_closes_reaches_a_device_that_reads_late() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({ "quotes": {
            "list": { "words": { "text": "Words", "max": 2000 } }, "see": "everyone", "each": 1000,
        } })))
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let words = json!({ "words": "a".repeat(2000) });
    for _ in 0..10 {
        let changes = (0..50).map(|_| add("quotes", &random(), &words)).collect();
        mina.change(app, Some(TODAY), changes).await.unwrap();
    }
    // The first ones are sent, and then he stops reading.
    for watch_id in 1..=60 {
        owen.send(Msg::WatchApp(v1::WatchApp {
            app_id: id_to_bytes(app),
            watch_id,
            round: None,
        }))
        .await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    world.set_time(NOON + DAY);
    // Wakes the server, which looks at every round.
    mina.watch(app, 1, None).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    for watch_id in 1..=60 {
        while owen
            .shown
            .get(&watch_id)
            .is_none_or(|shown| shown.day() != TOMORROW)
        {
            owen.receive().await;
        }
        assert_eq!(owen.shown[&watch_id].count("quotes"), 0);
    }
}

#[tokio::test]
async fn nobody_waits_for_someone_who_is_banned() {
    let world = World::new().await;
    let app = world.install(&krillion()).await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    mina.add(app, Some(TODAY), "dives", &dive(1)).await.unwrap();
    world.set_time(NOON + DAY);
    alex.watch(app, 1, None).await;
    let waiting = |shown: &Shown| who(shown.lists["dives"].facts.waiting.as_ref());
    assert_eq!(waiting(&alex.shown[&1]), Some([mina.me].into()));
    let ban = v1::BanUser {
        user_id: id_to_bytes(mina.me),
        ..v1::BanUser::default()
    };
    assert!(matches!(
        alex.command(Msg::BanUser(ban)).await,
        Event::Ack(_)
    ));
    alex.until(|shown| waiting(shown) == Some([].into())).await;
}

#[tokio::test]
async fn bots_cant_use_apps() {
    let world = World::new().await;
    let app = world.install(&krillion()).await;
    let (_, _, token) = create_account(
        &world.pool,
        Some(world.owner.id),
        "helper",
        "",
        Permissions::VIEW_CHANNEL,
    )
    .await
    .unwrap();
    let mut login = common::member("helper", "", "desk");
    login.auth = Some(v1::hello::Auth::BotToken((*token).clone()));
    let mut bot = world
        .sign_in(&Account {
            id: Id::nil(),
            login,
            bearer: String::new(),
        })
        .await;
    let apps = bot.manage(Msg::WatchApps(v1::WatchApps {})).await;
    assert_eq!(code(apps), ErrorCode::Forbidden);
    assert_eq!(bot.watch(app, 1, None).await, Some(ErrorCode::NotFound));
    let add = bot.add(app, Some(TODAY), "dives", &dive(1)).await;
    assert_eq!(code(add), ErrorCode::NotFound);
}

#[tokio::test]
async fn a_long_list_comes_in_parts_and_then_only_what_changed() {
    let world = World::new().await;
    let app = world
        .install(
            &json!({ "format": 1, "name": "Quotes", "data": { "quotes": {
            "list": { "words": { "text": "Words", "max": 2000 } },
            "see": "everyone", "change": "owner", "each": 1000,
        } } }),
        )
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let words = json!({ "words": "a".repeat(1990) });
    for _ in 0..12 {
        let changes = (0..50).map(|_| add("quotes", &random(), &words)).collect();
        mina.change(app, None, changes).await.unwrap();
    }
    owen.watch(app, 1, None).await;
    assert!(owen.updates.len() > 1, "{}", owen.updates.len());
    assert!(owen.updates[0].reset && owen.updates[0].more);
    assert!(
        owen.updates
            .iter()
            .all(|update| update.encoded_len() < 600 * 1024)
    );
    assert_eq!(owen.shown[&1].count("quotes"), 500);
    assert_eq!(owen.list("quotes").facts.count, Some(600));
    // Her own she gets all of.
    mina.watch(app, 1, None).await;
    assert_eq!(mina.shown[&1].count("quotes"), 600);

    let before = owen.updates.len();
    let new = mina
        .add(app, None, "quotes", &json!({ "words": "New" }))
        .await
        .unwrap();
    owen.until(|shown| shown.lists["quotes"].entries.contains_key(&new))
        .await;
    let [update] = &owen.updates[before..] else {
        panic!("{} updates", owen.updates.len() - before);
    };
    let list = &update.lists[0];
    assert_eq!((list.entries.len(), list.removed.len()), (1, 1));
    assert!(update.encoded_len() < 200);

    // One member can't fill the app for the others.
    let mut full = None;
    for _ in 0..8 {
        let changes = (0..50).map(|_| add("quotes", &random(), &words)).collect();
        if let Err(error) = mina.change(app, None, changes).await {
            full = Some(error.code());
            break;
        }
    }
    assert_eq!(full, Some(ErrorCode::Invalid), "each: 1000");
    owen.add(app, None, "quotes", &words).await.unwrap();
}

#[tokio::test]
async fn a_deleted_account_leaves_nothing_behind() {
    let world = World::new().await;
    let app = world
        .install(&daily(&json!({
            "films": { "list": { "title": { "text": "Title" } }, "see": "everyone" },
            "votes": { "list": { "film": { "entry": "Film", "list": "films" } }, "see": "everyone" },
        })))
        .await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    let film = mina
        .add(app, Some(TODAY), "films", &json!({ "title": "Alien" }))
        .await
        .unwrap();
    let vote = json!({ "film": text(&film) });
    owen.add(app, Some(TODAY), "votes", &vote).await.unwrap();
    drop(mina);
    delete_account(&world.pool, "mina").await.unwrap();
    owen.watch(app, 1, None).await;
    assert_eq!(owen.shown[&1].count("films"), 0);
    let votes: Vec<_> = owen.list("votes").entries.values().collect();
    assert_eq!(votes[0].item, r#"{"film":null}"#);
}
