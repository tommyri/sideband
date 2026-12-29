//! Thumbnail requests before and after a restart, from the HTTP route to a
//! mock publisher.

use std::{collections::HashMap, net::IpAddr, path::PathBuf, sync::Arc};

use axum::{
    Router,
    body::{Body, Bytes},
    http::{Request, StatusCode},
};
use ss_core::{ChannelKind, Id, Timestamp};
use tower::ServiceExt;

use super::{
    Thumbnails,
    fetch::Lookup,
    tests::{Mock, mock},
};
use crate::{
    auth::{self, Auth},
    db::{self, link_previews, messages, settings},
    perms::PermissionService,
};

const MIB: u64 = 1024 * 1024;

struct Rig {
    dir: tempfile::TempDir,
    server: Mock,
    pool: Arc<db::Pool>,
    page: String,
    token: String,
    user: Id,
    channel: Id,
    message: Id,
}

/// One run of the server.
struct Run {
    router: Router,
    perms: Arc<PermissionService>,
}

impl Rig {
    /// A message with a card for `http://site.test/`, whose main image and its
    /// alternatives are at these addresses of the publisher.
    async fn new(images: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let server = mock().await;
        let pool = Arc::new(db::Pool::open(dir.path().join("test.db")).await.unwrap());
        let page = "http://site.test/".to_owned();
        let mut urls = images
            .iter()
            .map(|(host, path)| format!("http://{host}:{}{path}", server.port));
        let mut conn = pool.write().await;
        let user = db::testing::user(&mut conn, 1).await.id;
        let channel = db::testing::text_channel(&mut conn, 2, user).await.id;
        let message = db::testing::message(&mut conn, 3, channel, user).await.id;
        messages::edit(&mut conn, message, &page, &[], false, Timestamp::now())
            .await
            .unwrap();
        let card = db::NewLinkPreview {
            url: page.clone(),
            status: db::PreviewStatus::Ready,
            title: Some("Story".to_owned()),
            description: None,
            image_url: urls.next(),
            alternates: urls.collect(),
            site_name: None,
            details: None,
            expires_at: Timestamp::now(),
        };
        link_previews::upsert(&mut conn, card).await.unwrap();
        let (token, token_hash) = auth::bot_token().unwrap();
        db::sessions::insert(
            &mut conn,
            db::NewSession {
                id: Id::generate(),
                user_id: user,
                token_hash,
                device_name: "test".to_owned(),
                expires_at: None,
            },
        )
        .await
        .unwrap();
        drop(conn);
        let rig = Self {
            dir,
            server,
            pool,
            page,
            token: token.to_string(),
            user,
            channel,
            message,
        };
        rig.link().await;
        rig
    }

    /// Attaches the card, which an edit without the link takes off.
    async fn link(&self) {
        let mut conn = self.pool.write().await;
        link_previews::link(&mut conn, self.message, &self.page, 0)
            .await
            .unwrap();
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("thumbnails")
    }

    /// Starts the server again with this preview setting changed.
    async fn restart_with(&self, key: &str, value: &str) -> Run {
        settings::set(&mut *self.pool.write().await, key, value)
            .await
            .unwrap();
        self.restart().await
    }

    async fn restart(&self) -> Run {
        let mut cfg = super::load_config(&self.pool).await;
        cfg.allow_loopback = true;
        let hosts = ["preview.test", "denied.test"];
        let here = vec![IpAddr::from([127, 0, 0, 1])];
        cfg.lookup = Lookup::Fixed(HashMap::from(hosts.map(|h| (h.to_owned(), here.clone()))));
        let thumbnails = Thumbnails::with_config(cfg, self.folder(), MIB).await;
        let perms = Arc::new(PermissionService::open(self.pool.clone()).await.unwrap());
        let auth = Arc::new(Auth::new(self.pool.clone()));
        Run {
            router: crate::http::messages::router_with(auth, perms.clone(), Arc::new(thumbnails)),
            perms,
        }
    }

    /// What a reader gets, or nothing when it is a 404.
    async fn load(&self, run: &Run, size: &str) -> Option<Bytes> {
        let request = Request::post(format!(
            "/api/v1/messages/{}/thumbnail?size={size}",
            self.message
        ))
        .header("authorization", format!("Bearer {}", self.token))
        .body(Body::from(self.page.clone()))
        .unwrap();
        let response = run.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        match status {
            StatusCode::OK => Some(body),
            StatusCode::NOT_FOUND => None,
            other => panic!("{other}"),
        }
    }

    fn requests(&self) -> usize {
        self.server.hits.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Every file of the cache, with its path below the folder.
    fn files(&self) -> Vec<(String, Vec<u8>)> {
        let list = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten();
        list(self.folder())
            .flat_map(|policy| list(policy.path()))
            .map(|file| {
                let path = file.path();
                let name = path.strip_prefix(self.folder()).unwrap();
                (name.display().to_string(), std::fs::read(&path).unwrap())
            })
            .collect()
    }

    async fn edit(&self, content: &str) {
        let mut conn = self.pool.write().await;
        messages::edit(
            &mut conn,
            self.message,
            content,
            &[],
            false,
            Timestamp::now(),
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn a_restart_reuses_pictures_without_asking_the_publisher() {
    let rig = Rig::new(&[("preview.test", "/image")]).await;
    let run = rig.restart().await;
    // Readers who ask at the same time share one download.
    let (one, two) = tokio::join!(rig.load(&run, "medium"), rig.load(&run, "medium"));
    let medium = one.unwrap();
    assert_eq!(Some(&medium), two.as_ref());
    assert_eq!(rig.requests(), 1);
    let small = rig.load(&run, "small").await.unwrap();
    assert_ne!(small, medium);
    assert_eq!(rig.requests(), 2);
    assert_eq!(rig.files().len(), 2);

    let run = rig.restart().await;
    let (one, two) = tokio::join!(rig.load(&run, "medium"), rig.load(&run, "medium"));
    assert_eq!((one, two), (Some(medium.clone()), Some(medium)));
    assert_eq!(rig.load(&run, "small").await, Some(small));
    assert_eq!(rig.requests(), 2, "both sizes came from the disk");
    // A size nobody asked for before is still downloaded.
    assert!(rig.load(&run, "large").await.is_some());
    assert_eq!(rig.requests(), 3);

    // Nothing on the disk says where a picture is from or who saw it.
    let (user, message) = (rig.user.to_string(), rig.message.to_string());
    for (name, data) in rig.files() {
        let text = format!("{name} {}", String::from_utf8_lossy(&data));
        for secret in ["preview.test", "site.test", "/image", &user, &message] {
            assert!(!text.contains(secret), "{secret}");
        }
    }
}

#[tokio::test]
async fn a_failure_is_not_kept_and_a_damaged_file_is_downloaded_again() {
    let rig = Rig::new(&[("preview.test", "/missing")]).await;
    let run = rig.restart().await;
    assert_eq!(rig.load(&run, "medium").await, None);
    assert_eq!(rig.files().len(), 0);
    let run = rig.restart().await;
    assert_eq!(rig.load(&run, "medium").await, None);
    assert_eq!(rig.requests(), 2);

    let rig = Rig::new(&[("preview.test", "/image")]).await;
    let run = rig.restart().await;
    let shown = rig.load(&run, "medium").await;
    let (name, data) = rig.files().remove(0);
    std::fs::write(rig.folder().join(&name), &data[..data.len() / 2]).unwrap();
    let run = rig.restart().await;
    assert_eq!(rig.load(&run, "medium").await, shown);
    assert_eq!(rig.requests(), 2);
    let run = rig.restart().await;
    assert_eq!(rig.load(&run, "medium").await, shown);
    assert_eq!(rig.requests(), 2, "the replacement is kept");
}

#[tokio::test]
async fn pictures_still_load_when_the_disk_is_unavailable() {
    let rig = Rig::new(&[("preview.test", "/image")]).await;
    // A file where the folder should be, on every system.
    std::fs::write(rig.folder(), b"").unwrap();
    let run = rig.restart().await;
    let shown = rig.load(&run, "medium").await;
    assert!(shown.is_some());
    assert_eq!(rig.load(&run, "medium").await, shown);
    assert_eq!(rig.requests(), 1, "kept in memory");
    let run = rig.restart().await;
    assert_eq!(rig.load(&run, "medium").await, shown);
    assert_eq!(rig.requests(), 2);
}

#[tokio::test]
async fn a_kept_picture_needs_access_to_a_message_that_still_has_the_link() {
    let rig = Rig::new(&[("preview.test", "/image")]).await;
    let run = rig.restart().await;
    let shown = rig.load(&run, "medium").await;
    assert!(shown.is_some());

    let run = rig.restart().await;
    rig.edit("no link").await;
    assert_eq!(rig.load(&run, "medium").await, None);
    rig.edit(&format!("<{}>", rig.page)).await;
    assert_eq!(rig.load(&run, "medium").await, None);
    // Even a stored card without its link in the text doesn't count.
    rig.link().await;
    assert_eq!(rig.load(&run, "medium").await, None);
    rig.edit(&rig.page).await;
    rig.link().await;
    run.perms.set_direct(rig.channel, ChannelKind::Dm, &[]);
    assert_eq!(rig.load(&run, "medium").await, None);
    run.perms
        .set_direct(rig.channel, ChannelKind::Dm, &[rig.user]);
    // The picture was on the disk all along.
    assert_eq!(rig.load(&run, "medium").await, shown);
    messages::soft_delete(&mut *rig.pool.write().await, rig.message, Timestamp::now())
        .await
        .unwrap();
    assert_eq!(rig.load(&run, "medium").await, None);
    let run = rig.restart().await;
    assert_eq!(rig.load(&run, "medium").await, None);
    assert_eq!(rig.files().len(), 1);
    assert_eq!(rig.requests(), 1);
}

#[tokio::test]
async fn new_host_rules_and_the_switch_apply_to_kept_pictures() {
    for (key, value) in [
        ("link_previews", "off"),
        ("link_preview_deny", "preview.test"),
        ("link_preview_deny", "site.test"),
        ("link_preview_allow", "site.test"),
    ] {
        let rig = Rig::new(&[("preview.test", "/image")]).await;
        let run = rig.restart().await;
        assert!(rig.load(&run, "medium").await.is_some());
        let run = rig.restart_with(key, value).await;
        assert_eq!(rig.load(&run, "medium").await, None, "{key}={value}");
        assert_eq!(rig.requests(), 1, "{key}={value}");
        assert_eq!(rig.files().len(), 0, "{key}={value}");
    }
}

#[tokio::test]
async fn a_denied_redirect_or_alternative_is_not_served_from_the_disk() {
    // The picture is at `denied.test`, behind an allowed address.
    let rig = Rig::new(&[("preview.test", "/elsewhere")]).await;
    let run = rig.restart().await;
    assert!(rig.load(&run, "medium").await.is_some());
    assert_eq!(rig.requests(), 2);
    let run = rig.restart_with("link_preview_deny", "denied.test").await;
    assert_eq!(rig.load(&run, "medium").await, None);
    assert_eq!(rig.requests(), 3, "only the allowed address is asked");

    // The main image fails, so the picture is the alternative.
    let rig = Rig::new(&[("preview.test", "/missing"), ("denied.test", "/image")]).await;
    let run = rig.restart().await;
    assert!(rig.load(&run, "medium").await.is_some());
    assert_eq!(rig.requests(), 2);
    let run = rig.restart_with("link_preview_deny", "denied.test").await;
    assert_eq!(rig.load(&run, "medium").await, None);
    assert_eq!(rig.requests(), 3);

    // The main image is denied, so an allowed alternative takes its place.
    let rig = Rig::new(&[("denied.test", "/image"), ("preview.test", "/image")]).await;
    let run = rig.restart().await;
    assert!(rig.load(&run, "medium").await.is_some());
    assert_eq!(rig.requests(), 1);
    let run = rig.restart_with("link_preview_deny", "denied.test").await;
    assert!(rig.load(&run, "medium").await.is_some());
    assert_eq!(rig.requests(), 2, "downloaded from the allowed address");
}
