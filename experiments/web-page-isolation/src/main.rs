//! Throwaway test: can Sideband show a web page written by anyone? See README.md.
#![allow(unexpected_cfgs)]
use std::{collections::HashMap, io::Write, sync::{Mutex, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use serde_json::{Value, json};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl, http::Response, webview::{NewWindowResponse, WebviewBuilder}};

static READY: AtomicBool = AtomicBool::new(false);
static BEATS: Mutex<Vec<(Instant, f64)>> = Mutex::new(Vec::new());
static SAID: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static PIDS: Mutex<Option<HashMap<String, i32>>> = Mutex::new(None);
const PAGES: [(&str, &str); 5] = [("/probe.html", include_str!("../pages/probe.html")), ("/hang.html", include_str!("../pages/hang.html")), ("/hog.html", include_str!("../pages/hog.html")), ("/draw.html", include_str!("../pages/draw.html")), ("/host.html", include_str!("../pages/host.html"))];

fn env(n: &str) -> String { std::env::var(n).unwrap_or_default() }
fn log(v: Value) { let mut f = std::fs::OpenOptions::new().create(true).append(true).open(env("OUT")).unwrap(); writeln!(f, "{v}").unwrap(); }
fn sleep(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }

#[tauri::command] fn ready() { READY.store(true, Ordering::SeqCst) }
#[tauri::command] fn beat(late: f64) { BEATS.lock().unwrap().push((Instant::now(), late)) }
/// Stands in for any of Sideband's own commands.
#[tauri::command] fn secret(from: String) { log(json!({ "command_ran_for": from })) }

/// What an app's page may do. The page can run any script of its own, so only what leaves matters.
fn policy(id: &str) -> String {
    let me = format!("sbapp://{id}");
    format!("default-src 'none'; script-src {me} blob: 'unsafe-inline' 'unsafe-eval'; style-src {me} 'unsafe-inline'; img-src {me} data: blob:; media-src {me} data: blob:; font-src {me} data:; connect-src {me}; worker-src blob:; frame-src 'none'; form-action 'none'; base-uri 'none'; webrtc 'block'; sandbox allow-scripts")
}
fn serve(scheme: &str, req: &tauri::http::Request<Vec<u8>>) -> Response<Vec<u8>> {
    let (id, path) = (req.uri().host().unwrap_or(""), req.uri().path());
    let mut r = Response::builder().header("access-control-allow-origin", "*").header("cache-control", "no-store").header("x-dns-prefetch-control", "off");
    if path == "/__say" { if let Ok(v) = serde_json::from_str::<Value>(&decode(req.uri().query().unwrap_or(""))) { log(json!({ "from": id, "said": v })); SAID.lock().unwrap().push(v) } return r.body(b"ok".to_vec()).unwrap() }
    if path == "/__ask" { return r.body(b"answer".to_vec()).unwrap() }
    let Some((_, page)) = PAGES.iter().find(|p| p.0 == path) else { return r.status(404).body(vec![]).unwrap() };
    if scheme == "sbhost" { r = r.header("content-security-policy", "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-src sbapp:") }
    else if id != "open" { r = r.header("content-security-policy", policy(id)) }
    r.header("content-type", "text/html").body(page.as_bytes().to_vec()).unwrap()
}
fn decode(s: &str) -> String { let b = s.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { o.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?')); i += 3 } else { o.push(b[i]); i += 1 } } String::from_utf8_lossy(&o).into_owned() }

fn guard(b: WebviewBuilder<tauri::Wry>, name: &str) -> WebviewBuilder<tauri::Wry> {
    let (name, n2, n3) = (name.to_owned(), name.to_owned(), name.to_owned());
    b.on_navigation(move |u| { let ok = name == "open" || matches!(u.scheme(), "tauri" | "sbapp" | "sbhost" | "about") ; if !ok { log(json!({ "navigation_stopped": u.as_str(), "in": name })) } ok })
     .on_new_window(move |u, _| { log(json!({ "new_window_asked": u.as_str(), "in": n2 })); NewWindowResponse::Deny })
     .on_download(move |_, e| { if let tauri::webview::DownloadEvent::Requested { url, .. } = e { log(json!({ "download_asked": url.as_str(), "in": n3 })) } false })
     .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
}
/// Finds the page's process. When asked to, switches off WebRTC, early name lookups and the microphone for this view.
#[allow(unsafe_code)]
fn look(w: &Webview, name: &str) -> i32 {
    let (tx, rx) = std::sync::mpsc::channel(); let off = env("PEER") == "off";
    let _ = w.with_webview(move |v| unsafe {
        use objc2::{msg_send, runtime::{AnyObject, Bool}, sel};
        let v = v.inner().cast::<AnyObject>(); let pid: i32 = msg_send![v, _webProcessIdentifier];
        let conf: *mut AnyObject = msg_send![v, configuration]; let prefs: *mut AnyObject = msg_send![conf, preferences];
        let can: Bool = msg_send![prefs, respondsToSelector: sel!(_setPeerConnectionEnabled:)];
        if off && can.as_bool() { let _: () = msg_send![prefs, _setPeerConnectionEnabled: Bool::NO]; let _: () = msg_send![prefs, _setDNSPrefetchingEnabled: Bool::NO]; let _: () = msg_send![prefs, _setMediaDevicesEnabled: Bool::NO];
            let all: *mut AnyObject = msg_send![objc2::class!(WKPreferences), _features]; let count: usize = msg_send![all, count];
            for i in 0..count { let f: *mut AnyObject = msg_send![all, objectAtIndex: i]; let k: *mut AnyObject = msg_send![f, key]; let k: *const std::ffi::c_char = msg_send![k, UTF8String]; if std::ffi::CStr::from_ptr(k).to_bytes().starts_with(b"LinkPreconnect") { let _: () = msg_send![prefs, _setEnabled: Bool::NO, forFeature: f]; } } }
        let _ = tx.send((pid, can.as_bool()));
    });
    let (pid, can) = rx.recv_timeout(Duration::from_secs(3)).unwrap_or((0, false));
    let mut p = PIDS.lock().unwrap(); if p.get_or_insert_default().insert(name.into(), pid) != Some(pid) { log(json!({ "process": pid, "of": name, "has_switches": can, "switched_off": off })) } pid
}
/// A real click in the middle of the view, sent only to this view.
#[allow(unsafe_code)]
fn click(w: &Webview) {
    let _ = w.with_webview(|v| unsafe {
        use objc2::{class, msg_send, runtime::AnyObject}; use objc2_foundation::NSPoint;
        let v = v.inner().cast::<AnyObject>(); let win: *mut AnyObject = msg_send![v, window]; let number: isize = msg_send![win, windowNumber];
        let none: *mut AnyObject = std::ptr::null_mut(); let at: NSPoint = msg_send![v, convertPoint: NSPoint::new(450., 300.), toView: none];
        for (kind, pressure) in [(1_usize, 1_f32), (2, 0.)] {
            let e: *mut AnyObject = msg_send![class!(NSEvent), mouseEventWithType: kind, location: at, modifierFlags: 0_usize, timestamp: 0_f64, windowNumber: number, context: none, eventNumber: 0_isize, clickCount: 1_isize, pressure: pressure];
            if kind == 1 { let _: () = msg_send![v, mouseDown: e]; } else { let _: () = msg_send![v, mouseUp: e]; }
        }
    });
}
#[allow(unsafe_code)]
fn megabytes(pid: i32) -> u64 { unsafe extern "C" { fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u64) -> i32; } let mut i = [0_u64; 64]; if unsafe { proc_pid_rusage(pid, 0, i.as_mut_ptr()) } == 0 { i[2 + 7] >> 20 } else { 0 } }
fn alive(pid: i32) -> bool { megabytes(pid) > 0 }

/// The three ways to show a page, and one with no protection at all.
fn show(app: &AppHandle, how: &str, page: &str) -> Option<Webview> {
    let url = |id: &str| format!("sbapp://{id}/{page}");
    if how == "inside" { app.get_webview("main").unwrap().eval(format!("put({:?})", url("inside"))).unwrap(); return None }
    let first = if how == "apart" { format!("sbhost://host/host.html?{}", url("apart").replace('&', "%26").replace('?', "%3F")) } else { url(how) };
    let blank = WebviewUrl::CustomProtocol("sbapp://blank/none".parse().unwrap());
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let b = guard(WebviewBuilder::new(format!("{how}{}", N.fetch_add(1, Ordering::Relaxed)), blank).incognito(true), how);
    // A proxy that isn't there: this view has no network at all. Its own files don't come over the network.
    let b = if env("PEER") == "off" { b.proxy_url("socks5://127.0.0.1:9".parse().unwrap()) } else { b };
    let v = app.get_window("main").unwrap().add_child(b, LogicalPosition::new(0., 30.), LogicalSize::new(900., 600.)).unwrap();
    look(&v, how); v.navigate(first.parse().unwrap()).unwrap(); sleep(150); look(&v, how); Some(v)
}
fn hide(app: &AppHandle, v: Option<Webview>) { match v { Some(v) => { let _ = v.close(); } None => { let _ = app.get_webview("main").unwrap().eval("clear()"); } } }
fn wait(mark: &str, key: &str, ms: u64) -> bool { let end = Instant::now() + Duration::from_millis(ms); while Instant::now() < end { if SAID.lock().unwrap().iter().any(|v| v["mark"] == mark && !v[key].is_null()) { return true } sleep(20) } log(json!({ "no_answer": mark, "about": key })); false }
/// How Sideband's own page did since `from`: how many beats, and the longest silence.
fn pulse(from: Instant) -> Value { let b = BEATS.lock().unwrap(); let (mut last, mut worst, mut n) = (from, 0, 0); for (at, _) in b.iter().filter(|x| x.0 >= from) { worst = worst.max((*at - last).as_millis()); last = *at; n += 1 } json!({ "beats": n, "longest_silence_ms": worst.max(last.elapsed().as_millis()) }) }

fn direct(app: &AppHandle) {
    let end = Instant::now() + Duration::from_secs(15); while !READY.load(Ordering::SeqCst) { if Instant::now() > end { log(json!({ "failed": "main never started" })); return } sleep(20) }
    let main = app.get_webview("main").unwrap(); let main_pid = look(&main, "main");
    let ask = |how: &str, more: &str| format!("port={}&udp={}&mark={how}{}{more}", env("PORT"), env("UDP"), env("TAG"));
    let ways: Vec<&str> = ["open", "direct", "apart", "inside"].into_iter().filter(|w| env("WAYS").is_empty() || env("WAYS").split(',').any(|x| x == *w)).collect(); let two: Vec<&str> = ways.iter().copied().filter(|w| matches!(*w, "apart" | "inside")).collect(); let tag = env("TAG");
    for phase in env("PHASES").split(',') {
        log(json!({ "phase": phase }));
        match phase {
            p if matches!(p, "probe" | "names") || p.starts_with("only=") => for &how in &ways { let v = show(app, how, &format!("probe.html?{}", ask(how, &if phase == "names" { "&names=1".to_owned() } else if phase == "probe" { String::new() } else { format!("&{}", phase.replace(' ', "%20")) }))); wait(&format!("{how}{tag}"), "probe", 9000); sleep(500); hide(app, v) },
            "leave" | "leave-names" => for &how in &ways {
                let tries = ["self", "replace", "meta", "form", "link", "blank", "open", "download", "outside", "parent", "top"];
                let shown: Vec<_> = tries.iter().map(|t| show(app, how, &format!("probe.html?{}", ask(how, &format!("&try={t}{}", if phase == "leave-names" { "&names=1" } else { "" }))))).collect();
                sleep(2500); for v in shown { hide(app, v) } sleep(200);
                log(json!({ "sideband_still_there_after": how, "pulse": { "value": pulse(Instant::now().checked_sub(Duration::from_millis(500)).unwrap()) }, "url": main.url().map(|u| u.to_string()).unwrap_or_default() }));
            },
            "draw" => for how in ways.iter().copied().filter(|w| *w != "open") { let from = Instant::now(); let v = show(app, how, &format!("draw.html?{}", ask(how, ""))); if env("CLICK") == "yes" { sleep(300); click(v.as_ref().unwrap_or(&main)); } wait(&format!("{how}{tag}"), "draw", 15000); log(json!({ "sideband_while_drawing": how, "pulse": pulse(from) })); hide(app, v) },
            "hog" => for &how in &two {
                let v = show(app, how, "hog.html"); let pid = v.as_ref().map_or(main_pid, |v| look(v, how)); let (mut top, mut stopped) = (0, None); let from = Instant::now();
                while from.elapsed() < Duration::from_secs(8) { top = top.max(megabytes(pid)); if top > 1000 { stopped = Some(from.elapsed().as_millis() as u64); break } sleep(20) }
                let t = Instant::now(); hide(app, v); let mut gone = None; while t.elapsed() < Duration::from_secs(5) { if megabytes(pid) < 300 { gone = Some(t.elapsed().as_millis() as u64); break } sleep(20) }
                log(json!({ "memory": how, "limit_reached_ms": stopped, "top_mb": top, "given_back_ms": gone, "after_mb": megabytes(pid), "sideband_mb": megabytes(main_pid), "pulse": pulse(from) }));
            },
            "stuck" => for &how in &two {
                let v = show(app, how, &format!("hang.html?{}", ask(how, ""))); wait(&format!("{how}{tag}"), "about", 3000); sleep(300); let from = Instant::now(); let pid = v.as_ref().map_or(main_pid, |v| look(v, how)); sleep(4000);
                log(json!({ "stuck": how, "same_process_as_sideband": pid == main_pid, "pulse_while_stuck": pulse(from) }));
                let t = Instant::now(); let killed = env("KILL") == "yes" && how == "apart"; if killed { #[allow(unsafe_code)] unsafe { libc::kill(pid, libc::SIGKILL); } } hide(app, v); let mut gone = None; while t.elapsed() < Duration::from_millis(if how == "apart" { 12000 } else { 2500 }) { if gone.is_none() && !alive(pid) { gone = Some(t.elapsed().as_millis() as u64) } sleep(20) } let after = pulse(t + Duration::from_millis(1500)); log(json!({ "stuck": how, "after_removing_it": after, "killed_it": killed, "its_process_gone_after_ms": gone }));
                if how == "inside" {
                    #[allow(unsafe_code)] unsafe { libc::kill(main_pid, libc::SIGKILL); } let t = Instant::now(); sleep(300); READY.store(false, Ordering::SeqCst); let _ = main.reload();
                    while !READY.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(8) { sleep(20) } log(json!({ "stuck": how, "killed_and_reloaded": READY.load(Ordering::SeqCst), "took_ms": t.elapsed().as_millis() as u64 }));
                }
            },
            _ => {}
        }
    }
    log(json!({ "done": true }));
}

fn main() {
    tauri::Builder::default()
        .register_uri_scheme_protocol("sbapp", |_, r| serve("sbapp", &r)).register_uri_scheme_protocol("sbhost", |_, r| serve("sbhost", &r))
        .invoke_handler(tauri::generate_handler![ready, beat, secret])
        .setup(|app| {
            #[cfg(target_os = "macos")] app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let window = tauri::window::WindowBuilder::new(app, "main").title("Sideband web page test").inner_size(900., 640.).always_on_top(true).visible_on_all_workspaces(true).focused(false).build()?;
            window.add_child(guard(WebviewBuilder::new("main", WebviewUrl::App("index.html".into())).incognito(true), "main"), LogicalPosition::new(0., 0.), LogicalSize::new(900., 640.))?;
            let h = app.handle().clone(); std::thread::spawn(move || { direct(&h); sleep(200); std::process::exit(0) }); Ok(())
        })
        .run(tauri::generate_context!()).unwrap();
}
