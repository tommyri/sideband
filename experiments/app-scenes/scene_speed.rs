//! How large can a scene be before it stutters, also while a screen is shared?
//! Throwaway. See experiments/app-scenes/README.md for how to run it.
//!
//! The page draws scenes and measures itself. On top of it, Sideband's own
//! presenter shows moving 1080p pictures at 60 a second. Each one is encoded
//! and decoded first, so this computer does the work of sharing and watching.
//! No screen, camera, microphone or server is used.
#[path = "../src/viewer_gpu.rs"]
mod viewer_gpu;
#[path = "../src/viewer_host.rs"]
mod viewer_host;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::Manager;
use viewer_gpu::{Gpu, Target};
use viewer_host::{Child, Rect};

const PAGE: &str = include_str!("scene_speed.html");
const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);

#[derive(Default)]
struct Video {
    on: AtomicBool,
    failed: Mutex<Option<String>>,
    /// When each picture was shown, and how long making it took.
    shown: Mutex<Vec<(Instant, Duration)>>,
    how: Mutex<String>,
}

fn pictures(video: &Video, child: &Arc<Child>) -> Result<(), String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    let size = moq_video::Size::new(1920, 1080);
    let mut frames = Vec::new();
    for phase in 0..8_usize {
        let mut rgba = vec![255_u8; 1920 * 1080 * 4];
        for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % 1920, i / 1920);
            pixel[0] = 40 + u8::try_from((x / 60 + phase) % 8).unwrap() * 20;
            pixel[1] = u8::try_from((x ^ (y + phase * 8)) & 127).unwrap();
            pixel[2] = 160;
        }
        frames.push(moq_video::Frame::new(
            moq_video::Surface::rgba(&rgba, size).map_err(|x| e(&x))?,
            moq_net::Timestamp::from_micros(0).unwrap(),
        ));
    }
    let mut config = moq_video::encode::Config::new(1920, 1080, moq_video::Rate::new(60, 1).unwrap());
    config.kind = moq_video::encode::Kind::Auto;
    let mut encoder = moq_video::encode::Encoder::new(&config).map_err(|x| e(&x))?;
    let mut decoder =
        ss_video::decode::VideoDecoder::open("avc3.64002a", bytes::Bytes::new(), false)
            .map_err(|x| e(&x))?;
    while !video.on.load(Ordering::Acquire) || child.size()?.width == 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    let instance = wgpu::Instance::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let (target, with) = (child.clone(), instance.clone());
    child
        .parent()
        .run_on_main_thread(move || tx.send(target.surface(&with)).unwrap())
        .map_err(|x| e(&x))?;
    let surface = rx.recv().map_err(|x| e(&x))??;
    let mut gpu = tauri::async_runtime::block_on(Gpu::new(child.clone(), instance, surface))?;
    *video.how.lock().unwrap() = format!("encode {}, decode {}", encoder.name(), decoder.backend());
    let start = Instant::now();
    let mut count = 0_u32;
    loop {
        let due = start + STEP * count;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        let on = video.on.load(Ordering::Acquire);
        if on {
            let began = Instant::now();
            let frame = &mut frames[count as usize % 8];
            frame.timestamp =
                moq_net::Timestamp::from_micros(u64::from(count) * 1_000_000 / 60).unwrap();
            for unit in encoder.encode(frame).map_err(|x| e(&x))? {
                // An H.264 keyframe carries its parameter sets, NAL type 7.
                let key = unit.payload.windows(4).any(|w| w[..3] == [0, 0, 1] && w[3] & 31 == 7);
                for picture in decoder
                    .decode(&unit.payload, count * 800, key)
                    .map_err(|x| e(&x))?
                {
                    if gpu.draw_timed(Some(&picture), None, None)? {
                        let now = Instant::now();
                        video.shown.lock().unwrap().push((now, now - began));
                    }
                }
            }
        }
        count += 1;
        // Skip what is already late, as the viewer does.
        while start + STEP * (count + 1) < Instant::now() {
            count += 1;
        }
    }
}

/// Pictures a second, the longest pause and the time each took, since last time.
fn counted(video: &Video) -> String {
    let shown = std::mem::take(&mut *video.shown.lock().unwrap());
    if let Some(problem) = &*video.failed.lock().unwrap() {
        return serde_json::json!({ "failed": problem }).to_string();
    }
    if shown.len() < 2 {
        return "{}".into();
    }
    let long = (shown[shown.len() - 1].0 - shown[0].0).as_secs_f64();
    let pause = shown.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
    let mut took: Vec<_> = shown.iter().map(|s| s.1).collect();
    took.sort_unstable();
    serde_json::json!({
        "fps": f64::from(u32::try_from(shown.len() - 1).unwrap()) / long,
        "pause": pause.as_secs_f64() * 1000.0,
        "took": took[took.len() * 95 / 100].as_secs_f64() * 1000.0,
        "how": *video.how.lock().unwrap(),
    })
    .to_string()
}

fn main() {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    let video: Arc<Video> = Arc::default();
    let child: Arc<Mutex<Option<Arc<Child>>>> = Arc::default();
    let (answers, place) = (video.clone(), child.clone());
    tauri::Builder::default()
        .register_uri_scheme_protocol("scene", move |context, request| {
            let query = request.uri().query().unwrap_or("").to_owned();
            let body = match request.uri().path() {
                "/" => PAGE.to_owned(),
                "/say" => {
                    println!("{query}");
                    String::new()
                }
                "/video" => {
                    let n: Vec<u32> = query.split(',').filter_map(|n| n.parse().ok()).collect();
                    let rect = (n.len() == 4)
                        .then(|| Rect { x: n[0], y: n[1], width: n[2], height: n[3] });
                    answers.on.store(rect.is_some(), Ordering::Release);
                    let child = place.lock().unwrap().clone().unwrap();
                    context
                        .app_handle()
                        .run_on_main_thread(move || child.place(rect).unwrap())
                        .unwrap();
                    String::new()
                }
                "/mode" => std::env::args().nth(1).unwrap_or_default(),
                "/counted" => counted(&answers),
                "/quit" => {
                    context.app_handle().exit(0);
                    String::new()
                }
                _ => String::new(),
            };
            tauri::http::Response::builder()
                .header("content-type", "text/html; charset=utf-8")
                .body(body.into_bytes())
                .unwrap()
        })
        .setup(move |app| {
            let window = tauri::WindowBuilder::new(app, "scenes")
                .title("Sideband · scene speed test")
                .inner_size(1440., 900.)
                .center()
                .always_on_top(true)
                .visible_on_all_workspaces(true)
                .focused(false)
                .build()?;
            window.add_child(
                tauri::webview::WebviewBuilder::new(
                    "scene",
                    tauri::WebviewUrl::CustomProtocol("scene://localhost/".parse()?),
                )
                .auto_resize(),
                tauri::LogicalPosition::new(0, 0),
                window.inner_size()?,
            )?;
            let host = Child::attach(window.clone())?;
            *child.lock().unwrap() = Some(host.clone());
            std::thread::spawn(move || {
                if let Err(problem) = pictures(&video, &host) {
                    *video.failed.lock().unwrap() = Some(problem);
                }
            });
            let app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(170));
                eprintln!("TIMED OUT");
                app.exit(1);
            });
            assert!(window.app_handle().get_window("scenes").is_some());
            Ok(())
        })
        .run(context)
        .expect("scene speed test");
}
