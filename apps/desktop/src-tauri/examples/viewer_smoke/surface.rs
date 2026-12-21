//! Compare the production presenter on a standalone window and a child over
//! a local, blank WKWebView. See docs/plan/notes/embedded-viewer.md.
use crate::{
    viewer_gpu::{Gpu, Target},
    viewer_host::{Child, Rect},
};
use mach2::{
    mach_time::{mach_timebase_info, mach_timebase_info_data_t},
    task::task_info,
    task_info::{TASK_POWER_INFO_V2, TASK_POWER_INFO_V2_COUNT, task_power_info_v2},
    traps::mach_task_self,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn position(child: &Arc<Child>, rect: Option<Rect>) {
    let view = child.clone();
    dispatch2::run_on_main(move |_| view.place(rect).unwrap());
}

#[allow(
    unsafe_code,
    reason = "Read only this process's Mach accounting counters"
)]
fn cpu_ns() -> u64 {
    let mut power = task_power_info_v2::default();
    let mut count = TASK_POWER_INFO_V2_COUNT;
    let mut base = mach_timebase_info_data_t::default();
    // SAFETY: Both outputs have the SDK layout. Count is in natural_t units.
    unsafe {
        assert_eq!(mach_timebase_info(&raw mut base), 0);
        assert_eq!(
            task_info(
                mach_task_self(),
                TASK_POWER_INFO_V2,
                (&raw mut power).cast(),
                &raw mut count
            ),
            0
        );
    }
    let cpu = power.cpu_energy.total_user + power.cpu_energy.total_system;
    cpu * u64::from(base.numer) / u64::from(base.denom)
}

// Read the GPU results only once, after the timed interval.
fn print_gpu(gpu: &Gpu, queries: &wgpu::QuerySet) {
    let buffer = |usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 600 * 8,
            usage,
            mapped_at_creation: false,
        })
    };
    let resolve = buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC);
    let result = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let mut enc = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    enc.resolve_query_set(queries, 0..600, &resolve, 0);
    enc.copy_buffer_to_buffer(&resolve, 0, &result, 0, 600 * 8);
    gpu.queue.submit([enc.finish()]);
    result
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.unwrap());
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let view = result.slice(..).get_mapped_range().unwrap();
    let mut times = Vec::new();
    for pair in view.as_chunks::<16>().0 {
        let start = u64::from_ne_bytes(pair[..8].try_into().unwrap());
        let end = u64::from_ne_bytes(pair[8..].try_into().unwrap());
        if end > start && start > 0 {
            times.push(u32::try_from(end - start).unwrap());
        }
    }
    times.sort_unstable();
    let ms = |x: u32| f64::from(x) * f64::from(gpu.queue.get_timestamp_period()) / 1e6;
    let n = times.len();
    assert!(n > 0);
    println!(
        "GPU pass {n} samples p50={:.4}ms p95={:.4}ms",
        ms(times[n / 2]),
        ms(times[n * 95 / 100])
    );
}

fn measure(gpu: &mut Gpu, name: &str) {
    const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);
    let size = moq_video::Size::new(1920, 1080);
    let mut pictures: Vec<_> = (0..8_u8)
        .map(|phase| {
            let mut rgba = vec![255_u8; 1920 * 1080 * 4];
            for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let stripe = u8::try_from(i % 1920 / 120).unwrap();
                pixel[0] = 40 + ((stripe + phase) % 8) * 20;
                pixel[1] = 64 + u8::try_from(i / 1920 / 8).unwrap();
                pixel[2] = 160;
            }
            moq_video::Frame::new(
                moq_video::Surface::rgba(&rgba, size).unwrap(),
                moq_net::Timestamp::from_micros(0).unwrap(),
            )
        })
        .collect();
    let mut samples = Vec::with_capacity(300);
    let mut deadline = Instant::now();
    for i in 0..60 {
        gpu.draw(Some(&pictures[i % 8]), None).unwrap();
        deadline += STEP;
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
    }
    let queries = gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
        label: None,
        ty: wgpu::QueryType::Timestamp,
        count: 600,
    });
    let cpu = cpu_ns();
    let start = Instant::now();
    let mut missed = 0;
    for i in 0..300_u32 {
        let frame = &mut pictures[i as usize % 8];
        frame.timestamp = moq_net::Timestamp::from_micros(u64::from(i) * 1_000_000 / 60).unwrap();
        let then = Instant::now();
        let stamps = wgpu::RenderPassTimestampWrites {
            query_set: &queries,
            beginning_of_pass_write_index: Some(i * 2),
            end_of_pass_write_index: Some(i * 2 + 1),
        };
        if gpu.draw_timed(Some(frame), None, Some(stamps)).unwrap() {
            samples.push(then.elapsed());
        }
        deadline = start + STEP * (i + 1);
        if Instant::now() > deadline {
            missed += 1;
        }
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
    }
    let elapsed = start.elapsed().as_secs_f64();
    let end = cpu_ns();
    print_gpu(gpu, &queries);
    samples.sort_unstable();
    let n = samples.len();
    assert!(n > 0, "No drawable submitted");
    let fps = f64::from(u32::try_from(n).unwrap()) / elapsed;
    let cpu_pct = Duration::from_nanos(end - cpu).as_secs_f64() * 100. / elapsed;
    println!(
        "{name} {n}/300 {fps:.2} fps p50={:?} p95={:?} missed={missed} cpu={cpu_pct:.2}%",
        samples[n / 2],
        samples[n * 95 / 100]
    );
}

fn check_popup(app: &tauri::AppHandle) {
    use tauri::Manager;
    let owner = app.clone();
    let (child, surface) = dispatch2::run_on_main(move |_| {
        let window = tauri::WindowBuilder::new(&owner, "viewer-probe")
            .title("Sideband · synthetic pop-out")
            .inner_size(640., 400.)
            .build()
            .unwrap();
        let child = Child::attach(window).unwrap();
        child
            .place(Some(Rect {
                x: 0,
                y: 46,
                width: 640,
                height: 350,
            }))
            .unwrap();
        let surface = child.clone().surface(&wgpu::Instance::default()).unwrap();
        (child, surface)
    });
    child.retire_popup();
    drop(child);
    assert!(app.get_window("viewer-probe").is_some());
    drop(surface);
    let until = Instant::now() + Duration::from_secs(2);
    while app.get_window("viewer-probe").is_some() {
        assert!(Instant::now() < until, "retired pop-out did not close");
        std::thread::sleep(Duration::from_millis(10));
    }
    println!("Pop-out survived until the last GPU reference was released");
}

fn check_layout(gpu: &mut Gpu, child: &Arc<Child>, rect: Rect) {
    child.hide();
    let until = Instant::now() + Duration::from_secs(2);
    while child.size().unwrap().width != 0 {
        assert!(
            Instant::now() < until,
            "picture survived while the GPU held its surface"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!gpu.draw_timed(None, None, None).unwrap());
    position(
        child,
        Some(Rect {
            x: 380,
            y: 96,
            width: 640,
            height: 360,
        }),
    );
    assert_eq!(child.size().unwrap(), tauri::PhysicalSize::new(640, 360));
    gpu.draw(None, Some("Room tile")).unwrap();
    gpu.recreate_surface().unwrap();
    assert!(gpu.draw_timed(None, Some("Restored tile"), None).unwrap());
    position(child, Some(Rect { x: 1919, ..rect }));
    assert!(!gpu.draw_timed(None, None, None).unwrap());
    position(child, Some(rect));
    println!("Child hide, move, resize and surface recovery passed");
}

pub fn run(mode: &str, context: tauri::Context<tauri::Wry>) {
    let mode = match mode {
        "child" => "child",
        "layout" => "layout",
        "window" => "window",
        _ => panic!("use child, layout or window"),
    };
    tauri::Builder::default()
        .setup(move |app| {
            let window = Arc::new(
                tauri::WindowBuilder::new(app, "probe")
                    .title(format!("Sideband · synthetic video · {mode}"))
                    .inner_size(960., 540.)
                    .center()
                    .closable(false)
                    .build()?,
            );
            window.on_window_event(|event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                }
            });
            let child = if mode == "window" {
                None
            } else {
                window.add_child(
                    tauri::webview::WebviewBuilder::new(
                        "room",
                        tauri::WebviewUrl::External("about:blank".parse()?),
                    )
                    .auto_resize(),
                    tauri::LogicalPosition::new(0, 0),
                    window.inner_size()?,
                )?;
                Some(Child::attach((*window).clone())?)
            };
            let app = app.handle().clone();
            std::thread::spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    // Tao may assign the backing scale only after the event loop starts.
                    window
                        .set_size(tauri::PhysicalSize::new(1920u32, 1080u32))
                        .unwrap();
                    let target = window.inner_size().unwrap();
                    println!("Target {target:?} scale {}", window.scale_factor().unwrap());
                    assert_eq!((target.width, target.height), (1920, 1080));
                    window.set_resizable(false).unwrap();
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();
                    let rect = Rect {
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                    };
                    let drawable: Arc<dyn Target> = if let Some(child) = &child {
                        position(child, Some(rect));
                        child.clone()
                    } else {
                        window
                    };
                    let instance = wgpu::Instance::default();
                    let surface = dispatch2::run_on_main({
                        let target = drawable.clone();
                        let instance = instance.clone();
                        move |_| target.surface(&instance).unwrap()
                    });
                    let mut gpu = runtime
                        .block_on(Gpu::with_features(
                            drawable,
                            instance,
                            surface,
                            wgpu::Features::TIMESTAMP_QUERY,
                        ))
                        .unwrap();
                    if mode == "layout" {
                        check_popup(&app);
                        check_layout(&mut gpu, child.as_ref().unwrap(), rect);
                    }
                    measure(&mut gpu, mode);
                }));
                app.exit(i32::from(result.is_err()));
            });
            Ok(())
        })
        .run(context)
        .expect("viewer prototype");
}
