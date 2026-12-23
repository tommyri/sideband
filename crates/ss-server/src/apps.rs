//! PROOF OF CONCEPT, never merged. Installed Sideband Apps.
//!
//! Apps live as one JSON file each beside the database. Their code is only
//! stored and handed out here: it never runs on the server.
use crate::{
    auth::Auth,
    db::{self, NewMessage, channels, messages, users},
    events::EventBus,
    handlers::to_proto,
    limits::{KeyedLimiter, quota},
    perms::PermissionService,
};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ss_apps::{App, Env, Member, Package, Post};
use ss_core::{ChannelKind, Id, Permissions};
use ss_proto::v1::{self, server_envelope::Msg};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Mutex;

#[derive(Clone, Serialize, Deserialize)]
struct Installed {
    app: App,
    /// The signed files, exactly as the author made them.
    file: String,
    previous: Option<String>,
    channel: Option<Id>,
}
/// Installed apps, their data and the clock that moves them.
pub struct Apps {
    dir: Option<PathBuf>,
    auth: Arc<Auth>,
    perms: Arc<PermissionService>,
    bus: EventBus,
    posts: KeyedLimiter<String>,
    all: Mutex<BTreeMap<String, Installed>>,
}
struct Refused(StatusCode, String);
impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
fn no(why: impl Into<String>) -> Refused { Refused(StatusCode::BAD_REQUEST, why.into()) }
fn broken<E: std::fmt::Display>(e: E) -> Refused {
    tracing::warn!("apps: {e}");
    Refused(StatusCode::INTERNAL_SERVER_ERROR, "The server couldn’t do that.".into())
}
type Reply = Result<Json<Value>, Refused>;

impl Apps {
    /// Loads what is installed. Without a directory nothing is kept on disk.
    pub fn open(dir: Option<PathBuf>, auth: Arc<Auth>, perms: Arc<PermissionService>, bus: EventBus) -> Arc<Self> {
        let mut all = BTreeMap::new();
        for entry in dir.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") { continue }
            match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
                Ok(app) => { all.insert(path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), app); }
                Err(e) => tracing::warn!("app {} can't be read: {e}", path.display()),
            }
        }
        let apps = Arc::new(Self { dir, auth, perms, bus, posts: KeyedLimiter::new(quota(20, Duration::from_secs(3))), all: Mutex::new(all) });
        let weak = Arc::downgrade(&apps);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let Some(apps) = weak.upgrade() else { break };
                apps.tick().await;
            }
        });
        apps
    }
    async fn members(&self) -> Result<Vec<Member>, db::Error> {
        let mut conn = self.perms.pool().read().await?;
        let active = users::active_member_ids(&mut conn).await?;
        Ok(users::list(&mut conn).await?.into_iter().filter(|u| active.contains(&u.id)).map(|u| Member {
            manager: self.manages(u.id), id: u.id.to_string(), name: if u.display_name.is_empty() { u.username } else { u.display_name },
        }).collect())
    }
    fn manages(&self, user: Id) -> bool { self.perms.check(user, None, Permissions::MANAGE_SERVER).is_ok() }
    async fn caller(&self, headers: &HeaderMap) -> Result<Id, Refused> {
        let who = || Refused(StatusCode::UNAUTHORIZED, "Sign in again.".into());
        let token = headers.get("authorization").and_then(|h| h.to_str().ok()).and_then(|h| h.strip_prefix("Bearer ")).ok_or_else(who)?;
        self.auth.authenticate_bearer(token).await.map(|a| a.user.id).map_err(|_| who())
    }
    async fn manager(&self, headers: &HeaderMap) -> Result<Id, Refused> {
        let user = self.caller(headers).await?;
        if self.manages(user) { Ok(user) } else { Err(Refused(StatusCode::FORBIDDEN, "You need Manage server to do that.".into())) }
    }
    fn save(&self, id: &str, app: Option<&Installed>) -> std::io::Result<()> {
        let Some(dir) = &self.dir else { return Ok(()) };
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{id}.json"));
        let Some(app) = app else { return std::fs::remove_file(path) };
        let part = path.with_extension("part");
        std::fs::write(&part, serde_json::to_vec(app)?)?;
        std::fs::rename(part, path)
    }
    fn changed(&self, id: &str) {
        self.bus.publish(None, Msg::AppChanged(v1::AppChanged { app: id.to_owned() }));
    }
    async fn tick(&self) {
        let Ok(members) = self.members().await else { return };
        let (now, zone) = ss_apps::clock();
        let env = Env { now, zone, members: &members };
        let mut say = Vec::new();
        {
            let mut all = self.all.lock().await;
            for (id, installed) in all.iter_mut() {
                let (changed, posts) = installed.app.tick(&env);
                if !changed { continue }
                if let Err(e) = self.save(id, Some(installed)) { tracing::warn!("app {id} wasn't saved: {e}"); }
                self.changed(id);
                if let Some(channel) = installed.channel { say.extend(posts.into_iter().map(|p| (id.clone(), installed.app.manifest.name.clone(), channel, p))); }
            }
        }
        for (id, name, channel, post) in say { let _ = self.say(&id, &name, channel, post).await; }
    }
    /// Writes a message as the app. The marker lets the desktop app draw its card.
    async fn say(&self, id: &str, name: &str, channel: Id, post: Post) -> Result<(), Refused> {
        self.posts.check(&id.to_owned()).map_err(|_| no("This app is writing too much. Wait a moment."))?;
        let mark = match post.card { Some(round) => format!("[[app:{id}/{round}]]"), None => String::new() };
        let content = [post.text.trim(), &mark].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        if content.is_empty() { return Ok(()) }
        let mut conn = self.perms.pool().write().await;
        self.text_channel(&mut conn, channel).await?;
        let hold = self.bus.hold().await;
        let stored = messages::insert(&mut conn, NewMessage { id: Id::generate(), channel_id: channel, author_id: None, webhook_id: None, webhook_name: Some(name.to_owned()), content, reply_to: None, mentions: Vec::new(), mentions_everyone: false }).await.map_err(broken)?;
        let wire = to_proto(&mut conn, &stored).await.map_err(|_| broken("message"))?;
        self.bus.publish(None, Msg::MessageCreated(v1::MessageCreated { message: Some(wire), nonce: None }));
        drop(hold);
        Ok(())
    }
    async fn text_channel(&self, conn: &mut sqlx::SqliteConnection, id: Id) -> Result<(), Refused> {
        let ok = channels::get(conn, id).await.map_err(broken)?.is_some_and(|c| c.deleted_at.is_none() && c.kind == ChannelKind::Text);
        if ok { Ok(()) } else { Err(no("Choose a text channel.")) }
    }
    fn about(&self, id: &str, i: &Installed, env: &Env<'_>, viewer: Id) -> Value {
        let package = Package::open(i.file.as_bytes()).ok();
        use sha2::{Digest, Sha256};
        let hash: String = Sha256::digest(&i.file).iter().take(8).map(|b| format!("{b:02x}")).collect();
        json!({ "id": id, "hash": hash, "manifest": i.app.manifest, "key": package.as_ref().map(|p| &p.key), "asks": package.map(|p| p.asks()), "channel": i.channel.map(|c| c.to_string()), "hasPrevious": i.previous.is_some(), "manages": self.manages(viewer), "look": i.app.view(env, &viewer.to_string(), None) })
    }
}

/// Routes for the public HTTPS listener.
pub fn router(apps: Arc<Apps>) -> Router {
    Router::new()
        .route("/api/v1/apps", get(list).post(install))
        .route("/api/v1/apps/{id}", get(look).delete(remove))
        .route("/api/v1/apps/{id}/file", get(file))
        .route("/api/v1/apps/{id}/change", post(change))
        .route("/api/v1/apps/{id}/back", post(back))
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .with_state(apps)
}
#[derive(Deserialize)]
struct Ask { round: Option<i64>, channel: Option<String> }
#[derive(Deserialize)]
struct Change { round: Option<i64>, changes: Vec<Value>, channel: Option<String> }

async fn list(State(s): State<Arc<Apps>>, h: HeaderMap) -> Reply {
    let me = s.caller(&h).await?;
    let members = s.members().await.map_err(broken)?;
    let (now, zone) = ss_apps::clock();
    let env = Env { now, zone, members: &members };
    let all = s.all.lock().await;
    Ok(Json(all.iter().map(|(id, i)| s.about(id, i, &env, me)).collect()))
}
async fn look(State(s): State<Arc<Apps>>, h: HeaderMap, Path(id): Path<String>, Query(q): Query<Ask>) -> Reply {
    let me = s.caller(&h).await?;
    let members = s.members().await.map_err(broken)?;
    let (now, zone) = ss_apps::clock();
    let all = s.all.lock().await;
    let i = all.get(&id).ok_or_else(|| no("This app isn’t installed any more."))?;
    Ok(Json(i.app.view(&Env { now, zone, members: &members }, &me.to_string(), q.round)))
}
async fn file(State(s): State<Arc<Apps>>, h: HeaderMap, Path(id): Path<String>) -> Result<String, Refused> {
    let _ = s.caller(&h).await?;
    s.all.lock().await.get(&id).map(|i| i.file.clone()).ok_or_else(|| no("This app isn’t installed any more."))
}
async fn install(State(s): State<Arc<Apps>>, h: HeaderMap, Query(q): Query<Ask>, body: Bytes) -> Reply {
    let _ = s.manager(&h).await?;
    let package = Package::open(&body).map_err(no)?;
    let file = String::from_utf8(body.to_vec()).map_err(|_| no("This isn’t a Sideband app file."))?;
    let channel = q.channel.map(|c| c.parse::<Id>().map_err(|_| no("Choose a text channel."))).transpose()?;
    if let Some(c) = channel { let mut conn = s.perms.pool().read().await.map_err(broken)?; s.text_channel(&mut conn, c).await?; }
    let members = s.members().await.map_err(broken)?;
    let (now, zone) = ss_apps::clock();
    let env = Env { now, zone, members: &members };
    let mut all = s.all.lock().await;
    if all.iter().any(|(id, i)| *id != package.id && i.app.manifest.commands.keys().any(|c| package.manifest.commands.contains_key(c))) { return Err(no("Another app here already has a command with that name.")) }
    let next = match all.get(&package.id) {
        Some(old) => Installed { app: old.app.update(package.manifest, &env).map_err(no)?, previous: if old.file == file { old.previous.clone() } else { Some(old.file.clone()) }, file, channel: channel.or(old.channel) },
        None if all.len() >= 50 => return Err(no("This server has 50 apps already.")),
        None => Installed { app: App::new(package.manifest, &env), previous: None, file, channel },
    };
    if next.app.manifest.posts && next.channel.is_none() { return Err(no("Choose the channel this app may write in.")) }
    s.save(&package.id, Some(&next)).map_err(broken)?;
    all.insert(package.id.clone(), next);
    s.changed(&package.id);
    Ok(Json(json!({ "id": package.id })))
}
async fn back(State(s): State<Arc<Apps>>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    let _ = s.manager(&h).await?;
    let members = s.members().await.map_err(broken)?;
    let (now, zone) = ss_apps::clock();
    let mut all = s.all.lock().await;
    let old = all.get(&id).ok_or_else(|| no("This app isn’t installed any more."))?;
    let file = old.previous.clone().ok_or_else(|| no("There is no earlier version."))?;
    let package = Package::open(file.as_bytes()).map_err(no)?;
    let next = Installed { app: old.app.update(package.manifest, &Env { now, zone, members: &members }).map_err(no)?, previous: Some(old.file.clone()), file, channel: old.channel };
    s.save(&id, Some(&next)).map_err(broken)?;
    all.insert(id.clone(), next);
    s.changed(&id);
    Ok(Json(json!({})))
}
async fn remove(State(s): State<Arc<Apps>>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    let _ = s.manager(&h).await?;
    let mut all = s.all.lock().await;
    if all.contains_key(&id) { s.save(&id, None).map_err(broken)?; all.remove(&id); s.changed(&id); }
    Ok(Json(json!({})))
}
async fn change(State(s): State<Arc<Apps>>, h: HeaderMap, Path(id): Path<String>, Json(c): Json<Change>) -> Reply {
    let me = s.caller(&h).await?;
    // A command answers where it was used, if this member may write there.
    let here = c.channel.map(|c| c.parse::<Id>().map_err(|_| no("Unknown channel."))).transpose()?;
    if let Some(here) = here { s.perms.check(me, Some(here), Permissions::SEND_MESSAGES).map_err(|_| no("You can’t write in this channel."))?; }
    let members = s.members().await.map_err(broken)?;
    let (now, zone) = ss_apps::clock();
    let env = Env { now, zone, members: &members };
    let (look, posts, name, channel) = {
        let mut all = s.all.lock().await;
        let i = all.get_mut(&id).ok_or_else(|| no("This app isn’t installed any more."))?;
        let mut next = i.clone();
        let posts = next.app.change(&env, &me.to_string(), c.round, &c.changes).map_err(no)?;
        // These words come from the member, so an app is no way around a channel's
        // rules. What the app's own rules write below was allowed when installing.
        if let (false, None, Some(to)) = (posts.is_empty(), here, i.channel) {
            s.perms.check(me, Some(to), Permissions::SEND_MESSAGES).map_err(|_| no("You can’t write in this app’s channel."))?;
        }
        // Something may have opened because of this, such as when everyone is in.
        let (_, more) = next.app.tick(&env);
        s.save(&id, Some(&next)).map_err(broken)?;
        *i = next;
        s.changed(&id);
        (i.app.view(&env, &me.to_string(), c.round), (posts, more), i.app.manifest.name.clone(), i.channel)
    };
    if !posts.0.is_empty() { tracing::info!(actor = %me, app = %id, "member wrote through an app"); }
    for (post, to) in posts.0.into_iter().map(|p| (p, here.or(channel))).chain(posts.1.into_iter().map(|p| (p, channel))) {
        if let Some(to) = to { s.say(&id, &name, to, post).await?; }
    }
    Ok(Json(look))
}
