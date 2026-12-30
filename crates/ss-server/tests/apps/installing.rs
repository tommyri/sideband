//! Installing, changing, updating and removing apps (#87).

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ErrorCode, client_envelope::Msg},
    validate::id_to_bytes,
};
use tower::ServiceExt;

use super::{Account, DAY, Device, NOON, TODAY, TOMORROW, World, code, dive, krillion, remove_app};

const MINA: [u8; 32] = [1; 32];
const OWEN: [u8; 32] = [2; 32];

/// A file with these rules, for an app of its own.
pub(crate) fn file(rules: &Value) -> Vec<u8> {
    let mut app = parts(rules);
    app["id"] = json!(Id::generate().to_string().to_lowercase());
    if rules["post"].is_object() {
        app["places"] = json!(["card", "room"]);
    }
    signed(&app, MINA)
}

/// The first version of an app that [`World::updates`] can update.
pub(crate) fn first(rules: &Value) -> Vec<u8> {
    signed(&parts(rules), MINA)
}

fn parts(rules: &Value) -> Value {
    json!({
        "id": "krillion", "version": "1.0", "author": "Mina", "rules": rules,
        "places": ["line", "room"], "code": "app({})",
    })
}

fn named() -> Value {
    let mut app = parts(&krillion());
    app["rules"]["name"] = json!("Krillion");
    app
}

fn signed(app: &Value, seed: [u8; 32]) -> Vec<u8> {
    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let app = app.to_string();
    let signature = key.sign(format!("sideband-app-1\n{app}").as_bytes());
    json!({
        "sideband": 1, "app": app,
        "key": STANDARD.encode(key.public_key()),
        "signature": STANDARD.encode(signature),
    })
    .to_string()
    .into_bytes()
}

/// Krillion, with `value` at `at`.
fn with(at: &str, value: Value) -> Value {
    let mut app = parts(&krillion());
    let (parent, name) = at.rsplit_once('/').unwrap();
    app.pointer_mut(parent).unwrap()[name] = value;
    app
}

struct Answer {
    status: StatusCode,
    etag: Option<String>,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    /// The status and code of a refusal.
    fn code(&self) -> (u16, String) {
        let code = self.json()["code"].as_str().unwrap_or("none").to_owned();
        (self.status.as_u16(), code)
    }

    fn id(&self) -> Id {
        assert_eq!(self.status, StatusCode::CREATED, "{:?}", self.json());
        self.json()["id"].as_str().unwrap().parse().unwrap()
    }
}

impl World {
    /// Gives an app from [`first`] new rules, in version 1.1.
    pub(crate) async fn updates(&self, app: Id, new: &Value) {
        let mut new = parts(new);
        new["version"] = json!("1.1");
        let path = format!("/{app}/file?revision=2");
        let done = self
            .http(&self.owner, "PUT", &path, signed(&new, MINA))
            .await;
        assert_eq!(done.status, StatusCode::NO_CONTENT);
    }

    async fn http(&self, who: &Account, method: &str, path: &str, file: Vec<u8>) -> Answer {
        self.http_with(who, method, path, file, None).await
    }

    async fn http_with(
        &self,
        who: &Account,
        method: &str,
        path: &str,
        file: Vec<u8>,
        known: Option<&str>,
    ) -> Answer {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1/apps{path}"))
            .header(header::AUTHORIZATION, format!("Bearer {}", who.bearer));
        if let Some(known) = known {
            request = request.header(header::IF_NONE_MATCH, known);
        }
        let request = request.body(Body::from(file)).unwrap();
        let answer = self.server.public_routes().oneshot(request).await.unwrap();
        let etag = answer.headers().get(header::ETAG);
        Answer {
            status: answer.status(),
            etag: etag.map(|etag| etag.to_str().unwrap().to_owned()),
            body: axum::body::to_bytes(answer.into_body(), usize::MAX)
                .await
                .unwrap()
                .into(),
        }
    }

    /// In the order they were written. Two within a millisecond have ids in any order.
    async fn actions(&self) -> Vec<String> {
        let mut conn = self.pool.read().await.unwrap();
        sqlx::query_scalar("SELECT action FROM audit_log WHERE action LIKE 'app.%' ORDER BY rowid")
            .fetch_all(&mut *conn)
            .await
            .unwrap()
    }
}

impl Device {
    pub(crate) async fn watch_apps(&mut self) {
        let before = self.apps.len();
        self.manage(Msg::WatchApps(v1::WatchApps {})).await.unwrap();
        while self.apps.len() == before {
            self.receive().await;
        }
    }

    /// Reads until the list of apps is as `there` says.
    async fn until_apps(&mut self, there: impl Fn(&[v1::InstalledApp]) -> bool) {
        while !self.apps.last().is_some_and(|last| there(&last.apps)) {
            self.receive().await;
        }
    }

    fn app(&self) -> &v1::InstalledApp {
        let [app] = &self.apps.last().unwrap().apps[..] else {
            panic!("expected one app, got {:?}", self.apps.last());
        };
        app
    }

    fn settings(&self) -> &v1::AppSettings {
        self.app().settings.as_ref().unwrap()
    }

    async fn access(&mut self, app: Id, revision: u32, roles: &[Id]) -> Result<(), v1::Error> {
        self.manage(Msg::SetAppAccess(v1::SetAppAccess {
            app_id: id_to_bytes(app),
            revision,
            everyone: roles.is_empty(),
            role_ids: roles.iter().copied().map(id_to_bytes).collect(),
            post_channel_id: None,
        }))
        .await
    }
}

pub(crate) fn restore(app: Id) -> Msg {
    Msg::RestoreApp(v1::RestoreApp {
        app_id: id_to_bytes(app),
    })
}

pub(crate) fn delete(app: Id) -> Msg {
    Msg::DeleteApp(v1::DeleteApp {
        app_id: id_to_bytes(app),
    })
}

#[tokio::test]
async fn an_app_comes_changes_and_goes() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let mina_account = world.member("mina").await;
    let mut mina = world.sign_in(&mina_account).await;
    alex.watch_apps().await;
    mina.watch_apps().await;
    assert!(alex.apps[0].apps.is_empty() && mina.apps[0].apps.is_empty());

    let first = signed(&named(), MINA);
    let found = world.http(&world.owner, "POST", "/check", first.clone());
    assert_eq!(
        found.await.json(),
        json!({ "name": "Krillion", "version": "1.0", "author": "Mina" })
    );
    let app = world.http(&world.owner, "POST", "", first.clone());
    let app = app.await.id();

    mina.until_apps(|apps| apps.len() == 1).await;
    let shown = mina.app();
    assert_eq!((&*shown.name, &*shown.version), ("Krillion", "1.0"));
    assert_eq!(shown.file_size as usize, first.len());
    assert!(shown.can_use);
    let places = [v1::AppPlace::Line, v1::AppPlace::Room].map(i32::from);
    assert_eq!(shown.places, places);
    assert_eq!(shown.installed_by, id_to_bytes(world.owner.id));
    // How it is set up is for those who manage apps.
    assert_eq!(shown.settings, None);
    alex.until_apps(|apps| apps.len() == 1).await;
    let revision = alex.settings().revision;
    assert!(alex.settings().everyone);

    // The file comes back as it was, and only once.
    let path = format!("/{app}/file");
    let got = world.http(&mina_account, "GET", &path, vec![]).await;
    assert_eq!((got.status, &got.body), (StatusCode::OK, &first));
    let etag = got.etag.unwrap();
    let again = world
        .http_with(&mina_account, "GET", &path, vec![], Some(&etag))
        .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");

    // Only for a role that Mina doesn't have.
    let owen = world.member("owen").await;
    let role = world.role(&mut alex, owen.id, Permissions::empty()).await;
    mina.watch(app, 1, None).await;
    alex.access(app, revision, &[role]).await.unwrap();
    mina.until_apps(<[_]>::is_empty).await;
    while !mina.ended.contains(&1) {
        mina.receive().await;
    }
    let got = world.http(&mina_account, "GET", &path, vec![]).await;
    assert_eq!(got.status, StatusCode::NOT_FOUND);
    // What Alex looked at before that is too old now.
    let old = alex.access(app, revision, &[]).await;
    assert_eq!(code(old), ErrorCode::Conflict);
    alex.until_apps(|apps| !apps[0].settings.as_ref().unwrap().everyone)
        .await;
    assert_eq!(alex.settings().role_ids, [id_to_bytes(role)]);
    let revision = alex.settings().revision;
    alex.access(app, revision, &[]).await.unwrap();
    mina.until_apps(|apps| apps.len() == 1).await;

    alex.manage(remove_app(app)).await.unwrap();
    mina.until_apps(<[_]>::is_empty).await;
    alex.until_apps(|apps| apps.len() == 1 && !apps[0].can_use)
        .await;
    alex.manage(restore(app)).await.unwrap();
    mina.until_apps(|apps| apps.len() == 1).await;
    alex.manage(remove_app(app)).await.unwrap();
    alex.manage(delete(app)).await.unwrap();
    alex.until_apps(<[_]>::is_empty).await;
    assert_eq!(
        world.actions().await,
        [
            "app.install",
            "app.access",
            "app.access",
            "app.remove",
            "app.restore",
            "app.remove",
            "app.delete"
        ]
    );
}

#[tokio::test]
async fn the_krillion_that_others_download_installs() {
    let world = World::new().await;
    let file = include_bytes!("../../../../examples/apps/krillion/krillion.sideband").to_vec();
    let _ = world.http(&world.owner, "POST", "", file).await.id();
}

#[tokio::test]
async fn a_removed_app_comes_back_with_everything_for_a_week() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let owen = world.member("owen").await;
    let path = signed(&parts(&krillion()), MINA);
    let app = world.http(&world.owner, "POST", "", path.clone()).await;
    let app = app.id();
    alex.watch_apps().await;
    mina.add(app, Some(TODAY), "dives", &dive(400))
        .await
        .unwrap();
    alex.watch(app, 1, None).await;
    assert_eq!(alex.shown[&1].count("dives"), 0);

    alex.manage(remove_app(app)).await.unwrap();
    while !alex.ended.contains(&1) {
        alex.receive().await;
    }
    // Nobody can use it, also not those who can bring it back.
    assert_eq!(alex.watch(app, 1, None).await, Some(ErrorCode::NotFound));
    let late = mina.add(app, Some(TODAY), "dives", &dive(1)).await;
    assert_eq!(code(late), ErrorCode::NotFound);
    let file = format!("/{app}/file");
    let got = world.http(&owen, "GET", &file, vec![]).await;
    assert_eq!(got.status, StatusCode::NOT_FOUND);
    // Its picture still shows to someone who manages apps.
    let got = world.http(&world.owner, "GET", &file, vec![]).await;
    assert_eq!(got.status, StatusCode::OK);
    alex.until_apps(|apps| !apps[0].can_use).await;
    let settings = alex.settings();
    assert_eq!(
        settings.deletes_at.unwrap() - settings.removed_at.unwrap(),
        7 * DAY
    );
    // It can't be changed, removed twice or installed beside itself.
    let revision = settings.revision;
    assert_eq!(
        code(alex.access(app, revision, &[]).await),
        ErrorCode::Conflict
    );
    assert_eq!(
        code(alex.manage(remove_app(app)).await),
        ErrorCode::Conflict
    );
    let twice = world.http(&world.owner, "POST", "", path.clone()).await;
    assert_eq!(twice.code(), (400, "removed".into()));
    assert_eq!(twice.json()["app"], json!(app.to_string()));

    // It was away while the round closed, so the seal opens when it is back.
    world.set_time(NOON + DAY);
    alex.manage(restore(app)).await.unwrap();
    alex.watch(app, 1, Some(TODAY)).await;
    assert_eq!(alex.shown[&1].count("dives"), 1);
    alex.watch(app, 1, None).await;
    assert_eq!(alex.shown[&1].day(), TOMORROW);
    assert_eq!(code(alex.manage(restore(app)).await), ErrorCode::Conflict);
    assert_eq!(code(alex.manage(delete(app)).await), ErrorCode::Conflict);

    // After a week nothing brings it back.
    alex.manage(remove_app(app)).await.unwrap();
    world.set_time(NOON + 8 * DAY + 60_000);
    assert_eq!(code(alex.manage(restore(app)).await), ErrorCode::NotFound);
    let got = world.http(&world.owner, "GET", &file, vec![]).await;
    assert_eq!(got.status, StatusCode::NOT_FOUND);
    // The server deletes it when it starts, and every hour.
    let _again = ss_server::connection::Server::open(world.pool.clone())
        .await
        .unwrap();
    tokio::time::timeout(super::DEADLINE, async {
        while world.actions().await.last().unwrap() != "app.delete" {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let _ = world.http(&world.owner, "POST", "", path).await.id();
}

#[tokio::test]
async fn an_update_keeps_what_members_added_and_never_opens_a_seal() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let app = world
        .http(&world.owner, "POST", "", signed(&parts(&krillion()), MINA))
        .await
        .id();
    alex.watch_apps().await;
    let revision = alex.settings().revision;
    let before = alex.app().file_hash.clone();
    mina.add(app, Some(TODAY), "dives", &dive(400))
        .await
        .unwrap();
    mina.watch(app, 1, None).await;
    alex.watch(app, 1, None).await;

    let check = format!("/{app}/check");
    let put = |revision: u32| format!("/{app}/file?revision={revision}");
    let refused = [
        (
            "cant_update",
            with("/rules/data/dives/see", json!("everyone")),
        ),
        ("cant_update", with("/rules/round/at", json!("01:00"))),
        ("cant_update", with("/rules/data", json!({}))),
        ("other_app", with("/id", json!("another"))),
    ];
    for (expected, new) in refused {
        let new = signed(&new, MINA);
        let checked = world.http(&world.owner, "POST", &check, new.clone()).await;
        assert_eq!(checked.code(), (400, expected.into()));
        let saved = world.http(&world.owner, "PUT", &put(revision), new).await;
        assert_eq!(saved.code(), (400, expected.into()));
    }
    let other = signed(&with("/version", json!("1.1")), OWEN);
    let other = world.http(&world.owner, "PUT", &put(revision), other).await;
    assert_eq!(other.code(), (400, "other_author".into()));
    assert_eq!(alex.app().file_hash, before);

    // A new field gets its value in what is there already.
    let mut new = with("/version", json!("1.1"));
    new["rules"]["data"]["dives"]["list"]["note"] =
        json!({ "text": "Note", "starts": "It’s \"new\"" });
    let new = signed(&new, MINA);
    let old = world
        .http(&world.owner, "PUT", &put(revision + 1), new.clone())
        .await;
    assert_eq!(old.status, StatusCode::CONFLICT);
    let checked = world.http(&world.owner, "POST", &check, new.clone()).await;
    assert_eq!(checked.json()["version"], json!("1.1"));
    let done = world.http(&world.owner, "PUT", &put(revision), new).await;
    assert_eq!(done.status, StatusCode::NO_CONTENT);
    alex.until_apps(|apps| apps[0].version == "1.1").await;
    assert_ne!(alex.app().file_hash, before);
    assert_eq!(alex.settings().revision, revision + 1);
    mina.until(|shown| {
        shown.lists["dives"].entries.values().any(|entry| {
            let item: Value = serde_json::from_str(&entry.item).unwrap();
            item["note"] == json!("It’s \"new\"")
        })
    })
    .await;
    // Alex hasn't dived, and learns nothing about hers.
    alex.watch(app, 2, None).await;
    assert_eq!(alex.shown[&2].count("dives"), 0);
    assert_eq!(alex.shown[&1].count("dives"), 0);
}

#[tokio::test]
async fn a_file_that_cant_be_used_says_why_and_changes_nothing() {
    let world = World::new().await;
    let good = signed(&parts(&krillion()), MINA);
    let changed = String::from_utf8(good.clone()).unwrap();
    let changed = changed.replace("\\\"1.0\\\"", "\\\"9.0\\\"").into_bytes();
    assert_ne!(changed, good);
    let mut newer: Value = serde_json::from_slice(&good).unwrap();
    newer["sideband"] = json!(2);
    // Someone else's key beside a signature that isn't theirs.
    let mut forged: Value = serde_json::from_slice(&good).unwrap();
    let theirs: Value = serde_json::from_slice(&signed(&parts(&krillion()), OWEN)).unwrap();
    forged["key"] = theirs["key"].clone();
    // A signature over the same text for something else.
    let key = Ed25519KeyPair::from_seed_unchecked(&MINA).unwrap();
    let mut plain: Value = serde_json::from_slice(&good).unwrap();
    let text = plain["app"].as_str().unwrap().to_owned();
    plain["signature"] = json!(STANDARD.encode(key.sign(text.as_bytes())));
    let picture = |bytes: &[u8]| with("/picture", json!(STANDARD.encode(bytes)));

    let cases = [
        ("not_an_app", b"\x89PNG\r\n\x1a\n".to_vec()),
        ("not_an_app", Vec::new()),
        ("not_an_app", b"{}".to_vec()),
        ("not_an_app", good[..good.len() / 2].to_vec()),
        ("changed", changed),
        ("changed", forged.to_string().into_bytes()),
        ("changed", plain.to_string().into_bytes()),
        ("newer", newer.to_string().into_bytes()),
        ("newer", signed(&with("/page", json!("<html>")), MINA)),
        ("newer", signed(&with("/rules/store", json!({})), MINA)),
        // It would show as a card, and says that it has none.
        (
            "mistake",
            signed(
                &with("/rules/post", json!({ "says": "Open", "about": "dives" })),
                MINA,
            ),
        ),
        ("newer", signed(&with("/rules/format", json!(2)), MINA)),
        (
            "mistake",
            signed(&with("/rules/data/dives/see", json!("all")), MINA),
        ),
        ("mistake", signed(&with("/rules", json!(null)), MINA)),
        (
            "mistake",
            signed(&with("/version", json!("1.0-beta")), MINA),
        ),
        ("mistake", signed(&with("/id", json!("../krillion")), MINA)),
        ("mistake", signed(&with("/author", json!(" ")), MINA)),
        (
            "mistake",
            signed(&with("/places", json!(["line", "line"])), MINA),
        ),
        ("mistake", signed(&with("/places", json!([])), MINA)),
        ("mistake", signed(&with("/code", json!("")), MINA)),
        (
            "mistake",
            signed(&with("/source", json!({ "a.js": 1 })), MINA),
        ),
        (
            "mistake",
            signed(&picture(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), MINA),
        ),
        (
            "mistake",
            signed(&picture(b"GIF89a\x01\x00\x01\x00\x00\x00\x00"), MINA),
        ),
    ];
    for (index, (expected, file)) in cases.into_iter().enumerate() {
        for path in ["/check", ""] {
            let answer = world.http(&world.owner, "POST", path, file.clone()).await;
            assert_eq!(answer.code(), (400, expected.into()), "case {index} {path}");
        }
    }
    let large = vec![b' '; 4 * 1024 * 1024 + 1];
    let large = world.http(&world.owner, "POST", "/check", large).await;
    assert_eq!(large.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(world.actions().await, Vec::<String>::new());
    let app = world
        .http(&world.owner, "POST", "", good.clone())
        .await
        .id();
    let twice = world.http(&world.owner, "POST", "", good).await;
    assert_eq!(twice.code(), (400, "installed".into()));
    assert_eq!(twice.json()["app"], json!(app.to_string()));
    // The same name from another author is another app.
    let other = signed(&parts(&krillion()), OWEN);
    assert_ne!(world.http(&world.owner, "POST", "", other).await.id(), app);
}

#[tokio::test]
async fn only_someone_who_manages_apps_changes_them() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let account = world.member("mina").await;
    let mut mina = world.sign_in(&account).await;
    let good = signed(&parts(&krillion()), MINA);
    let app = world
        .http(&world.owner, "POST", "", good.clone())
        .await
        .id();
    // Every other right doesn't help.
    let others = Permissions::MANAGE_SERVER | Permissions::MANAGE_ROLES;
    let _ = world.role(&mut alex, mina.me, others).await;
    for (method, path) in [
        ("POST", String::new()),
        ("POST", "/check".into()),
        ("POST", format!("/{app}/check")),
        ("PUT", format!("/{app}/file?revision=1")),
    ] {
        let answer = world.http(&account, method, &path, good.clone()).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{method} {path}");
        let stranger = Account {
            bearer: "nobody".into(),
            ..account.clone()
        };
        let answer = world.http(&stranger, method, &path, good.clone()).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    for command in [remove_app(app), restore(app), delete(app)] {
        assert_eq!(code(mina.manage(command).await), ErrorCode::Forbidden);
    }
    let access = mina.access(app, 1, &[]).await;
    assert_eq!(code(access), ErrorCode::Forbidden);

    // With it, the list tells how each app is set up, at once.
    mina.watch_apps().await;
    assert_eq!(mina.app().settings, None);
    let role = world
        .role(&mut alex, mina.me, Permissions::MANAGE_APPS)
        .await;
    mina.until_apps(|apps| apps[0].settings.is_some()).await;
    let revision = mina.settings().revision;
    for (everyone, roles, expected) in [
        (false, vec![], ErrorCode::Invalid),
        (true, vec![role], ErrorCode::Invalid),
        (false, vec![Id::generate()], ErrorCode::NotFound),
    ] {
        let answer = mina
            .manage(Msg::SetAppAccess(v1::SetAppAccess {
                app_id: id_to_bytes(app),
                revision,
                everyone,
                role_ids: roles.into_iter().map(id_to_bytes).collect(),
                post_channel_id: None,
            }))
            .await;
        assert_eq!(code(answer), expected);
    }
    for roles in ["", "x", "?"] {
        let path = format!("?roles={roles}");
        let answer = world.http(&account, "POST", &path, good.clone()).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    }
    // For another role only: Mina can't use it, and still looks after it.
    let owen = world.member("owen").await;
    let other = world.role(&mut alex, owen.id, Permissions::empty()).await;
    mina.access(app, revision, &[other]).await.unwrap();
    mina.until_apps(|apps| !apps[0].can_use).await;
    let got = world
        .http(&account, "GET", &format!("/{app}/file"), vec![])
        .await;
    assert_eq!(got.status, StatusCode::OK);
    mina.manage(remove_app(app)).await.unwrap();
}

#[tokio::test]
async fn an_account_that_is_deleted_leaves_a_removed_app_too() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let app = world.install(&krillion()).await;
    let mut mina = world.joins("mina").await;
    mina.add(app, Some(TODAY), "dives", &dive(1)).await.unwrap();
    alex.manage(remove_app(app)).await.unwrap();
    drop(mina);
    ss_server::handlers::delete_account(&world.pool, "mina")
        .await
        .unwrap();
    world.set_time(NOON + DAY);
    alex.manage(restore(app)).await.unwrap();
    alex.watch(app, 1, Some(TODAY)).await;
    assert_eq!(alex.shown[&1].count("dives"), 0);
}

#[tokio::test]
async fn an_update_cant_make_an_app_larger_than_its_limit() {
    let world = World::new().await;
    let mut mina = world.joins("mina").await;
    let mut old = parts(&krillion());
    old["rules"]["data"]["notes"] = json!({
        "list": { "n": { "number": "N" } }, "see": "everyone", "lasts": "always", "each": 1000,
    });
    let app = world
        .http(&world.owner, "POST", "", signed(&old, MINA))
        .await
        .id();
    for _ in 0..40 {
        mina.add(app, None, "notes", &json!({ "n": 1 }))
            .await
            .unwrap();
    }
    let mut new = old;
    for field in 0..15 {
        new["rules"]["data"]["notes"]["list"][format!("f{field}")] =
            json!({ "text": "T", "starts": "x".repeat(1500), "max": 2000 });
    }
    let new = signed(&new, MINA);
    let check = format!("/{app}/check");
    let fits = world.http(&world.owner, "POST", &check, new.clone()).await;
    assert_eq!(fits.status, StatusCode::OK, "{:?}", fits.json());
    // 2,560 of them, straight in the database: small now, and 58 MB after.
    let mut writer = world.pool.write().await;
    for _ in 0..6 {
        sqlx::query(
            "INSERT INTO app_entries (app_id, id, list, round, user_id, at, version, size, item)
             SELECT app_id, randomblob(16), list, round, user_id, at, version, size, item
             FROM app_entries WHERE list = 'notes'",
        )
        .execute(&mut *writer)
        .await
        .unwrap();
    }
    drop(writer);
    let mut alex = world.sign_in(&world.owner).await;
    alex.watch_apps().await;
    let path = format!("/{app}/file?revision={}", alex.settings().revision);
    let full = world.http(&world.owner, "PUT", &path, new).await;
    assert_eq!(full.code(), (400, "cant_update".into()));
}
