//! An app from its file to what a member sees, against a real server.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;
use ss_client_core::ServerAddr;
use std::time::Duration;

/// A signed file with an app that has one list.
fn file(version: &str) -> Vec<u8> {
    let app = json!({
        "id": "shopping", "version": version, "author": "Mina", "places": ["line", "room"],
        "code": "app({})",
        "rules": { "format": 1, "name": "Shopping", "data": { "items": {
            "list": { "what": { "text": "What?" } }, "see": "everyone",
        } } },
    })
    .to_string();
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let signature = key.sign(format!("sideband-app-1\n{app}").as_bytes());
    json!({
        "sideband": 1, "app": app,
        "key": STANDARD.encode(key.public_key()), "signature": STANDARD.encode(signature),
    })
    .to_string()
    .into_bytes()
}

/// The next event for the webview that `wanted` finds something in.
async fn next<T>(
    events: &mut broadcast::Receiver<ClientEvent>,
    wanted: impl Fn(AppsEvent) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let event = event_view(events.recv().await.unwrap());
            if let Some(found) = event.and_then(&wanted) {
                return found;
            }
        }
    })
    .await
    .expect("the event never came")
}

fn only_app(event: AppsEvent) -> Option<ServerApp> {
    match event {
        AppsEvent::List { mut apps } => apps.pop(),
        _ => None,
    }
}

fn items(event: AppsEvent) -> Option<AppListView> {
    match event {
        AppsEvent::Update { mut update } => update.lists.pop(),
        _ => None,
    }
}

/// The owner of a new server, which goes away with the folder.
async fn owner() -> (tempfile::TempDir, Client) {
    let dir = tempfile::tempdir().unwrap();
    let pool = ss_server::db::Pool::open(dir.path().join("server.db"));
    let pool = Arc::new(pool.await.unwrap());
    let invite = ss_server::auth::ensure_owner_invite(&pool).await.unwrap();
    let config = ss_server::config::Config::default();
    let identity = ss_server::tls::prepare(&config, dir.path()).await.unwrap();
    let endpoint = ss_net::server::Endpoint::bind_resolver(
        "127.0.0.1:0".parse().unwrap(),
        identity.resolver(),
    )
    .unwrap();
    let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = ServerAddr {
        host: "127.0.0.1".into(),
        port: endpoint.local_addr().unwrap().port(),
        https_port: tcp.local_addr().unwrap().port(),
    };
    tokio::spawn(server.clone().run(endpoint));
    tokio::spawn(ss_server::http::hardening::serve_tls(
        tcp,
        server.public_routes(),
        identity.https_config(),
        std::future::pending(),
    ));
    let state = AppState::open(&dir.path().join("app")).unwrap();
    let fingerprint = identity.fingerprint_slot().load().unwrap();
    ss_net::pins::PinStore::set(&*state.pins, &address.id().unwrap(), fingerprint).unwrap();
    let client = Client::connect_with_storage(
        address.clone(),
        crate::test_support::member(&address, "owner", &invite.unwrap()),
        state.pins.clone(),
        state.storage.clone(),
    )
    .await
    .unwrap();
    (dir, client)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_app_from_its_file_to_what_it_keeps() {
    let (_dir, client) = owner().await;
    let mut events = client.subscribe();
    client.watch_apps(v1::WatchApps {}).await.unwrap();
    let names = roles(&client.state().read());
    assert!(!names.is_empty() && names.iter().all(|role| role.name != "User"));

    // Changed by someone on the way.
    let mut changed = file("1.0");
    let at = changed.windows(8).position(|part| part == b"Shopping");
    changed[at.unwrap()] = b's';
    let refused = client.check_app_file(None, changed).await.unwrap_err();
    assert_eq!(file_error(refused).code, "app_changed");
    let large = client.install_app(vec![b' '; ss_client_core::apps::MAX_FILE + 1], None, None);
    assert_eq!(file_error(large.await.unwrap_err()).code, "app_too_large");

    let found = client.check_app_file(None, file("1.0")).await.unwrap();
    assert_eq!((&*found.name, &*found.version), ("Shopping", "1.0"));
    let id = client.install_app(file("1.0"), None, None).await.unwrap();
    let app = next(&mut events, only_app).await;
    assert_eq!(app.id, id.to_string());
    assert_eq!(app.places, [AppPlaceName::Line, AppPlaceName::Room]);
    let settings = app.settings.unwrap();
    assert!(app.can_use && settings.everyone);
    let hash = data_encoding::HEXLOWER.decode(app.hash.as_bytes()).unwrap();
    assert_eq!(client.app_file(id, &hash).await.unwrap(), file("1.0"));
    let other = client.app_file(id, &[0; 32]).await.unwrap_err();
    assert_eq!(file_error(other).code, "conflict");
    let again = client.check_app_file(None, file("1.0")).await.unwrap_err();
    let again = file_error(again);
    assert_eq!(
        (&*again.code, again.detail),
        ("app_installed", Some(id.to_string()))
    );

    let watch = v1::WatchApp {
        app_id: wire(id),
        watch_id: 3,
        round: None,
    };
    client.watch_app(watch).await.unwrap();
    let empty = next(&mut events, items).await;
    assert_eq!(empty.facts.unwrap().count, Some(0));
    let item = json!({ "what": "Milk" }).as_object().unwrap().clone();
    let add = |chosen: Option<&str>| v1::ChangeApp {
        app_id: wire(id),
        round: None,
        changes: vec![
            app_change(AppChangeInput::Add {
                list: "items".into(),
                id: chosen.map(Into::into),
                item: item.clone(),
            })
            .unwrap(),
        ],
    };
    // The answer to the first got lost, so it is sent again.
    let chosen = "5R9ZK3M7Q2V8X4N6T1W0YABCDE";
    client.change_app(add(Some(chosen))).await.unwrap();
    client.change_app(add(Some(chosen))).await.unwrap();
    let list = next(&mut events, items).await;
    assert_eq!(list.entries[0].item, item);
    assert_eq!(list.entries[0].id, chosen);
    client.change_app(add(None)).await.unwrap();
    let list = next(&mut events, items).await;
    assert_eq!(list.facts.unwrap().count, Some(2));

    client
        .update_app(id, settings.revision, file("1.1"))
        .await
        .unwrap();
    let late = client.update_app(id, settings.revision, file("1.2")).await;
    assert_eq!(file_error(late.unwrap_err()).code, "conflict");
    let app = next(&mut events, only_app).await;
    assert_eq!(app.version, "1.1");

    let late = v1::SetAppAccess {
        app_id: wire(id),
        revision: settings.revision,
        everyone: true,
        role_ids: Vec::new(),
        post_channel_id: None,
    };
    let late = client.set_app_access(late).await.unwrap_err();
    assert_eq!(command_error(late).code, "conflict");
    let app_id = wire(id);
    client.remove_app(v1::RemoveApp { app_id }).await.unwrap();
    let ended = next(&mut events, |event| match event {
        AppsEvent::Ended { watch_id } => Some(watch_id),
        _ => None,
    });
    assert_eq!(ended.await, 3);
}
