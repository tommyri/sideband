//! PROOF OF CONCEPT, never merged. Sideband Apps in the desktop app.
//!
//! - App files are read and checked here. Their code is served to a worker
//!   from memory, with a policy that allows that one script and nothing else.
//! - A test room runs the server's own rules on this computer with pretend
//!   friends. Try and `sideband dev` both use it.
//! - `SIDEBAND_POC_DIR` keeps everything, keys included, in one folder that
//!   can be deleted. Without it this build refuses to start, so it can never
//!   touch a real profile.
use crate::{commands::{api_error, parse_server_id}, state::{AppState, lock}, types::ApiError};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use ss_apps::{App, Env, Member, Package, Post};
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};

pub fn root() -> PathBuf {
    std::env::var_os("SIDEBAND_POC_DIR").map(PathBuf::from).unwrap_or_else(|| {
        eprintln!("This is the Sideband Apps proof of concept. Start it with: node experiments/sideband-apps/run.mjs");
        std::process::exit(2)
    })
}
fn who() -> String {
    std::env::var("SIDEBAND_POC_WHO").ok().filter(|w| w.chars().all(|c| c.is_ascii_lowercase())).unwrap_or_else(|| "you".into())
}
pub fn home() -> PathBuf { root().join(who()) }
pub fn identifier() -> String { format!("com.sideband.appspoc.{}", who()) }

fn no(why: impl Into<String>) -> ApiError { ApiError::new("app", why) }

struct Held { package: Package, bytes: Vec<u8> }
struct Room { hash: String, app: App, members: Vec<Member>, moved: i64, said: Vec<Value>, sent: BTreeMap<String, String> }
#[derive(Default)]
pub struct Apps {
    files: Mutex<HashMap<String, Held>>,
    rooms: Mutex<HashMap<String, Room>>,
    answers: Mutex<HashMap<u64, std::sync::mpsc::Sender<String>>>,
}

// ---------- The window, and the only two scripts an app's worker can load
pub fn window(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config = app.config().app.windows[0].clone();
    let handle = app.handle().clone();
    let mut builder = tauri::WebviewWindowBuilder::from_config(app, &config)?
        .title(if who() == "you" { "Sideband Apps PoC — Alex".to_owned() } else { "Sideband Apps PoC — Noah".to_owned() })
        .data_directory(home().join("web"))
        .on_web_resource_request(move |request, response| {
            let path = request.uri().path();
            let Some(name) = path.strip_prefix("/app-worker/") else { return };
            let hash = request.uri().query().unwrap_or("");
            let hash = if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) { hash } else { "none" };
            let origin = format!("{}://{}", request.uri().scheme_str().unwrap_or("tauri"), request.uri().authority().map_or("localhost", |a| a.as_str()));
            let body = if name == "starter.js" { Some(include_str!("apps_starter.js").to_owned()) } else {
                let apps = handle.state::<Apps>();
                let files = lock(&apps.files);
                name.strip_suffix(".js").and_then(|h| files.get(h)).map(|f| f.package.code.clone())
            };
            let headers = response.headers_mut();
            headers.insert("content-type", "text/javascript".parse().expect("static"));
            headers.insert("cache-control", "no-store".parse().expect("static"));
            headers.insert("content-security-policy", format!("default-src 'none'; script-src {origin}/app-worker/{hash}.js; worker-src 'none'").parse().expect("ascii"));
            *response.status_mut() = if body.is_some() { tauri::http::StatusCode::OK } else { tauri::http::StatusCode::NOT_FOUND };
            *response.body_mut() = body.unwrap_or_default().into_bytes().into();
        });
    #[cfg(target_os = "macos")]
    {
        // Two windows of the same program must not share saved settings.
        let mut id = *b"sideband-poc----";
        for (slot, b) in id[12..].iter_mut().zip(who().bytes()) { *slot = b }
        builder = builder.data_store_identifier(id);
    }
    // Checks must also run while the window is behind others.
    if std::env::var_os("SIDEBAND_POC_DRIVE").is_some() {
        builder = builder.background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
    }
    if who() != "you" { builder = builder.position(180.0, 120.0) }
    builder.build()?;
    watch_projects(app.handle().clone());
    drive(app.handle().clone());
    Ok(())
}

// ---------- App files
fn hold(apps: &Apps, bytes: Vec<u8>) -> Result<Value, ApiError> {
    use sha2::{Digest, Sha256};
    let package = Package::open(&bytes).map_err(no)?;
    let hash: String = Sha256::digest(&bytes).iter().take(8).map(|b| format!("{b:02x}")).collect();
    let info = json!({ "hash": hash, "id": package.id, "manifest": package.manifest, "asks": package.asks(), "key": package.key, "size": bytes.len(), "source": package.source.keys().collect::<Vec<_>>() });
    lock(&apps.files).insert(hash, Held { package, bytes });
    Ok(info)
}
#[derive(Deserialize)]
#[serde(tag = "from", rename_all = "camelCase")]
pub enum Source {
    Chat { server: String, attachment: String, filename: String },
    Installed { server: String, app: String },
}
#[tauri::command]
pub async fn apps_file(state: State<'_, AppState>, apps: State<'_, Apps>, source: Source) -> Result<Value, ApiError> {
    let client = |server: &str| state.client(&parse_server_id(server)?).ok_or_else(|| no("Reconnect to this server first."));
    let bytes = match source {
        Source::Chat { server, attachment, filename } => {
            let session = client(&server)?.attachment_session().await.map_err(api_error)?;
            session.download(attachment.parse().map_err(|_| no("Unknown file."))?, &filename).await.map_err(api_error)?
        }
        Source::Installed { server, app } => client(&server)?.apps("GET", &[&app, "file"], &[], None).await.map_err(api_error)?.map_err(no)?.into_bytes(),
    };
    hold(&apps, bytes)
}
/// Requests under `/api/v1/apps` only. The token never reaches the page.
#[tauri::command]
pub async fn apps_request(state: State<'_, AppState>, server: String, method: String, path: Vec<String>, query: HashMap<String, String>, body: Option<Value>) -> Result<Value, ApiError> {
    let client = state.client(&parse_server_id(&server)?).ok_or_else(|| no("Reconnect to this server first."))?;
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    let query: Vec<(&str, String)> = query.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    let text = client.apps(&method, &path, &query, body.map(|b| b.to_string().into_bytes())).await.map_err(api_error)?.map_err(no)?;
    serde_json::from_str(&text).map_err(|_| no("The server’s answer can’t be read."))
}
#[tauri::command]
pub async fn apps_install(state: State<'_, AppState>, apps: State<'_, Apps>, server: String, hash: String, channel: Option<String>) -> Result<Value, ApiError> {
    let bytes = lock(&apps.files).get(&hash).map(|f| f.bytes.clone()).ok_or_else(|| no("Open the app file again."))?;
    let client = state.client(&parse_server_id(&server)?).ok_or_else(|| no("Reconnect to this server first."))?;
    let query: Vec<_> = channel.into_iter().map(|c| ("channel", c)).collect();
    let text = client.apps("POST", &[], &query, Some(bytes)).await.map_err(api_error)?.map_err(no)?;
    serde_json::from_str(&text).map_err(|_| no("The server’s answer can’t be read."))
}
/// Gives back the signed file, to post in a channel.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn apps_bytes(apps: State<'_, Apps>, hash: String) -> Result<String, ApiError> {
    lock(&apps.files).get(&hash).map(|f| STANDARD.encode(&f.bytes)).ok_or_else(|| no("Open the app file again."))
}
/// Writes the source as a new project beside the others.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn apps_remix(apps: State<'_, Apps>, hash: String) -> Result<String, ApiError> {
    let files = lock(&apps.files);
    let package = &files.get(&hash).ok_or_else(|| no("Open the app file again."))?.package;
    if package.source.is_empty() { return Err(no("This app came without its source.")) }
    let slug: String = package.manifest.name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let folder = (1..100).map(|n| root().join("..").join("my-apps").join(if n == 1 { format!("{slug}-remix") } else { format!("{slug}-remix-{n}") })).find(|p| !p.exists()).ok_or_else(|| no("Too many remixes."))?;
    let failed = |e: std::io::Error| no(format!("The source couldn’t be saved: {e}"));
    std::fs::create_dir_all(&folder).map_err(failed)?;
    for (name, text) in &package.source {
        // Plain relative paths only: a file must not write outside its folder.
        if !Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_))) || name.contains('\\') || name.contains(':') || !remixable(name) { continue }
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().expect("inside folder")).map_err(failed)?;
        std::fs::write(path, text).map_err(failed)?;
    }
    // A new app of your own: a fresh id, and nothing else from the old settings,
    // so nobody's scripts or dependencies come along.
    let mut id = [0u8; 8];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut id).map_err(|_| no("Try again."))?;
    let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
    let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    // Guides and settings come from the kit: an agent or editor would follow a stranger's.
    std::fs::write(folder.join("AGENTS.md"), include_str!("../../../../experiments/sideband-apps/sdk/template/AGENTS.md")).map_err(failed)?;
    std::fs::write(folder.join("tsconfig.json"), include_str!("../../../../experiments/sideband-apps/sdk/template/tsconfig.json")).map_err(failed)?;
    let settings = json!({ "name": name, "private": true, "type": "module", "sideband": { "id": id, "version": 1 } });
    std::fs::write(folder.join("package.json"), format!("{settings:#}\n")).map_err(failed)?;
    let cli = root().join("..").join("sideband.mjs");
    let cli = std::fs::canonicalize(&cli).unwrap_or(cli).to_string_lossy().trim_start_matches(r"\\?\").to_owned();
    Ok(if cli.contains(' ') { format!("node \"{cli}\" dev {name}") } else { format!("node {cli} dev {name}") })
}

/// Only what an app is made of. No hidden folders, settings or instructions.
fn remixable(name: &str) -> bool {
    let low = name.to_lowercase();
    let file = low.rsplit('/').next().unwrap_or_default();
    !low.split('/').any(|part| part.starts_with('.') || part == "node_modules")
        && !matches!(file, "package.json" | "tsconfig.json" | "jsconfig.json")
        && [".ts", ".tsx", ".js", ".jsx", ".json", ".txt"].iter().any(|end| file.ends_with(end))
}

// ---------- The test room: the real rules, with pretend friends
fn friends() -> Vec<Member> {
    [("you", "You", true), ("mina", "Mina", false), ("owen", "Owen", false), ("jules", "Jules", false)].map(|(id, name, manager)| Member { id: id.into(), name: name.into(), manager }).to_vec()
}
impl Room {
    fn act(&mut self, f: impl FnOnce(&mut App, &Env<'_>) -> Result<Vec<Post>, String>) -> Result<(), ApiError> {
        let (now, zone) = ss_apps::clock();
        let members = self.members.clone();
        let env = Env { now: now + self.moved, zone, members: &members };
        let mut posts = f(&mut self.app, &env).map_err(no)?;
        posts.extend(self.app.tick(&env).1);
        self.said.extend(posts.into_iter().map(|p| json!({ "text": p.text, "card": p.card, "at": env.now })));
        let extra = self.said.len().saturating_sub(50);
        self.said.drain(..extra);
        Ok(())
    }
    fn show(&mut self, round: Option<i64>) -> Value {
        let (now, zone) = ss_apps::clock();
        let env = Env { now: now + self.moved, zone, members: &self.members };
        let (mut looks, mut proof) = (serde_json::Map::new(), serde_json::Map::new());
        for m in &self.members {
            let look = self.app.view(&env, &m.id, round);
            let text = look.to_string();
            let sealed = self.app.sealed(&env, &m.id);
            let leaked = sealed.iter().filter(|s| text.contains(*s)).count();
            // The clock changes every time, so leave it out of what "changed" means.
            let mut quiet = look.clone(); quiet["now"] = Value::Null;
            let changed = self.sent.insert(m.id.clone(), quiet.to_string()).is_none_or(|old| old != quiet.to_string());
            proof.insert(m.id.clone(), json!({ "bytes": text.len(), "sealed": sealed.len(), "leaked": leaked, "changed": changed }));
            looks.insert(m.id.clone(), look);
        }
        json!({ "hash": self.hash, "manifest": self.app.manifest, "members": self.members, "looks": looks, "proof": proof, "said": self.said, "now": env.now })
    }
}
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Act {
    /// Opens the room, or puts a new version of the app into it.
    Open { hash: String },
    Look,
    Change { by: String, changes: Vec<Value> },
    /// Moves the clock forward.
    Later { minutes: i64 },
    /// To a minute before midnight, or to eight the next morning.
    Night { next: bool },
    Restart,
}
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn apps_room(apps: State<'_, Apps>, room: String, round: Option<i64>, act: Act) -> Result<Value, ApiError> {
    let mut rooms = lock(&apps.rooms);
    let mut note = None;
    if let Act::Open { hash } = &act {
        let manifest = lock(&apps.files).get(hash).map(|f| f.package.manifest.clone()).ok_or_else(|| no("Open the app file again."))?;
        let fresh = || { let (now, zone) = ss_apps::clock(); let members = friends(); Room { hash: hash.clone(), app: App::new(manifest.clone(), &Env { now, zone, members: &members }), members, moved: 0, said: vec![], sent: BTreeMap::new() } };
        match rooms.get_mut(&room) {
            None => { rooms.insert(room.clone(), fresh()); }
            Some(old) if old.hash != *hash => {
                let (now, zone) = ss_apps::clock();
                match old.app.update(manifest.clone(), &Env { now: now + old.moved, zone, members: &old.members }) {
                    Ok(app) => { old.app = app; old.hash.clone_from(hash); }
                    Err(why) => { note = Some(format!("{why}. The test room started over.")); rooms.insert(room.clone(), fresh()); }
                }
            }
            Some(_) => {}
        }
    }
    let r = rooms.get_mut(&room).ok_or_else(|| no("This test room has closed."))?;
    match act {
        Act::Open { .. } | Act::Look => r.act(|_, _| Ok(vec![]))?,
        Act::Change { by, changes } => r.act(|app, env| app.change(env, &by, round, &changes))?,
        Act::Later { minutes } => { r.moved += minutes.clamp(0, 60 * 24 * 40) * 60_000; r.act(|_, _| Ok(vec![]))?; }
        Act::Night { next } => {
            let (now, zone) = ss_apps::clock();
            let day = 86_400_000;
            let local = now + r.moved + i64::from(zone) * 60_000;
            let midnight = local - local.rem_euclid(day) + day;
            r.moved += midnight - local + if next { 8 * 3_600_000 } else { -60_000 };
            r.act(|_, _| Ok(vec![]))?;
        }
        Act::Restart => {
            let (now, zone) = ss_apps::clock();
            r.members = friends(); r.moved = 0; r.said.clear(); r.sent.clear();
            r.app = App::new(r.app.manifest.clone(), &Env { now, zone, members: &r.members });
        }
    }
    let mut shown = r.show(round);
    shown["note"] = json!(note);
    Ok(shown)
}

// ---------- Apps being written right now, from `sideband dev`
fn projects(apps: &Apps) -> Value {
    let mut out = Vec::new();
    // Only the maker's own window shows what they are making.
    if who() != "you" { return out.into() }
    for entry in std::fs::read_dir(root().join("dev")).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") { continue }
        let Some(mut project) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        project["room"] = format!("dev:{}", path.file_stem().unwrap_or_default().to_string_lossy()).into();
        if let Some(file) = project["file"].take().as_str() {
            match hold(apps, file.as_bytes().to_vec()) {
                Ok(info) => project["info"] = info,
                Err(e) => project["error"] = e.message.into(),
            }
        }
        out.push(project);
    }
    out.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_owned());
    out.into()
}
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn apps_projects(apps: State<'_, Apps>) -> Value { projects(&apps) }
fn watch_projects(app: AppHandle) {
    std::thread::spawn(move || {
        let mut before = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let mut now: Vec<_> = std::fs::read_dir(root().join("dev")).into_iter().flatten().flatten().map(|e| format!("{:?}{:?}", e.file_name(), e.metadata().and_then(|m| m.modified()).ok())).collect();
            now.sort();
            let now = now.concat();
            if now != before { before = now; let _ = app.emit("ss://apps-projects", ()); }
        }
    });
}
/// How this window joins the local server by itself, the first time.
#[tauri::command]
pub fn apps_join() -> Value {
    std::fs::read(home().join("join.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}
/// The first window invites the second one.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn apps_invite(join: Value) -> Result<(), ApiError> {
    let friend = root().join("noah");
    if who() != "you" || friend.exists() { return Ok(()) }
    std::fs::create_dir_all(&friend).and_then(|()| std::fs::write(friend.join("join.json"), join.to_string())).map_err(|e| no(e.to_string()))
}
#[tauri::command]
pub fn apps_joined() { let _ = std::fs::remove_file(home().join("join.json")); }

// ---------- Automatic tests: runs a script in this window. Off unless asked for.
fn drive(app: AppHandle) {
    use std::io::{Read, Write};
    let Ok(port) = std::env::var("SIDEBAND_POC_DRIVE") else { return };
    std::thread::spawn(move || {
        let listener = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).expect("drive port");
        for (n, stream) in listener.incoming().flatten().enumerate() {
            let mut stream = stream;
            let mut code = String::new();
            if stream.read_to_string(&mut code).is_err() { continue }
            if code == "front" { if let Some(w) = app.get_webview_window("main") { let _ = w.show(); let _ = w.set_focus(); } let _ = stream.write_all(b"true"); continue }
            if let Some(path) = code.strip_prefix("picture:") { picture(&app, path.to_owned()); let _ = stream.write_all(b"true"); continue }
            let (send, answer) = std::sync::mpsc::channel();
            lock(&app.state::<Apps>().answers).insert(n as u64, send);
            let script = format!("(async()=>{{let json;try{{json=JSON.stringify(await(async()=>{{{code}\n}})()??null)}}catch(e){{json=JSON.stringify({{failed:String(e&&e.stack||e)}})}}__TAURI_INTERNALS__.invoke('apps_answer',{{n:{n},json}})}})()");
            if let Some(w) = app.get_webview_window("main") { let _ = w.eval(script); }
            let reply = answer.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| "{\"failed\":\"no answer\"}".into());
            let _ = stream.write_all(reply.as_bytes());
        }
    });
}
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn apps_answer(apps: State<'_, Apps>, n: u64, json: String) {
    if let Some(send) = lock(&apps.answers).remove(&n) { let _ = send.send(json); }
}

/// The page draws itself to a file, for checks. It sees nothing but this window's page.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn picture(app: &AppHandle, path: String) {
    use objc2::{msg_send, runtime::AnyObject};
    let (send, done) = std::sync::mpsc::channel();
    let Some(w) = app.get_webview_window("main") else { return };
    let _ = w.with_webview(move |view| {
        let block = block2::RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
            if !image.is_null() {
                // SAFETY: WebKit hands over a live NSImage, used only in this callback.
                unsafe {
                    let data: *mut AnyObject = msg_send![image, TIFFRepresentation];
                    let to = objc2_foundation::NSString::from_str(&path);
                    let _: bool = msg_send![data, writeToFile: &*to, atomically: true];
                }
            }
            let _ = send.send(());
        });
        let view = view.inner().cast::<AnyObject>();
        // SAFETY: `view` is this window's WKWebView, on the main thread.
        unsafe { let _: () = msg_send![view, takeSnapshotWithConfiguration: std::ptr::null::<AnyObject>(), completionHandler: &*block]; }
    });
    let _ = done.recv_timeout(Duration::from_secs(5));
}
#[cfg(not(target_os = "macos"))]
fn picture(_: &AppHandle, _: String) {}
