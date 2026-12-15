//! Compare the production presenter on a standalone window and a child over
//! a local, blank WKWebView. See docs/plan/notes/embedded-viewer.md.
use crate::viewer_gpu::Gpu;
use mach2::{
    mach_time::{mach_timebase_info, mach_timebase_info_data_t},
    task::task_info,
    task_info::{TASK_POWER_INFO_V2, TASK_POWER_INFO_V2_COUNT, task_power_info_v2},
    traps::mach_task_self,
};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSAutoresizingMaskOptions as Mask, NSView};
use std::{
    ptr::NonNull,
    sync::Arc,
    time::{Duration, Instant},
};
use wgpu::rwh::{AppKitDisplayHandle, AppKitWindowHandle};

#[allow(unsafe_code, reason = "AppKit child creation on the main thread only")]
fn child_surface(
    window: &tauri::Window,
    instance: &wgpu::Instance,
) -> Result<wgpu::Surface<'static>, Box<dyn std::error::Error>> {
    let main = MainThreadMarker::new().unwrap();
    window.add_child(
        tauri::webview::WebviewBuilder::new(
            "room",
            tauri::WebviewUrl::External("about:blank".parse()?),
        ),
        tauri::LogicalPosition::new(0, 0),
        window.inner_size()?,
    )?;
    // SAFETY: Tauri returns this live window's content view. AppKit retains the
    // subview until the window closes. Close is prevented until the worker has
    // dropped the surface and exited. Neither view is reparented during a run.
    unsafe {
        let parent = &*window.ns_view()?.cast::<NSView>();
        let video = NSView::initWithFrame(NSView::alloc(main), parent.bounds());
        video.setAutoresizingMask(Mask::ViewWidthSizable | Mask::ViewHeightSizable);
        parent.addSubview(&video);
        Ok(
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_window_handle: AppKitWindowHandle::new(NonNull::from(&*video).cast()).into(),
                raw_display_handle: Some(AppKitDisplayHandle::new().into()),
            })?,
        )
    }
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

pub fn run(mode: &str, context: tauri::Context<tauri::Wry>) {
    let mode = match mode {
        "child" => "child",
        "window" => "window",
        _ => panic!("use child or window"),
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
            let instance = wgpu::Instance::default();
            let surface = if mode == "child" {
                child_surface(&window, &instance)?
            } else {
                instance.create_surface(window.clone())?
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
                    let mut gpu = runtime
                        .block_on(Gpu::with_features(
                            window,
                            instance,
                            surface,
                            wgpu::Features::TIMESTAMP_QUERY,
                        ))
                        .unwrap();
                    measure(&mut gpu, mode);
                }));
                app.exit(i32::from(result.is_err()));
            });
            Ok(())
        })
        .run(context)
        .expect("viewer prototype");
}
