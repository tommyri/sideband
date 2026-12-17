//! Opt-in isolation checks for display and window sound. Two expected
//! tones must arrive and two unrelated ones must be absent. Keep only
//! tone scores, never audio.
//!
//! On Windows run:
//! cargo run -p ss-audio --features share-audio --example share_isolation -- --check
//! Replace --check with --check-window for Windows window audio.
//! On macOS use distinct app bundles as described in T-196.

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    share_isolation::run()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("This test requires Windows or macOS.");
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod share_isolation {
    #[cfg(windows)]
    mod platform;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use ss_audio::{
        app_audio,
        platform::share::{Capture, Window},
    };
    use std::{
        env,
        f64::consts::TAU,
        io::{BufRead, BufReader, Write},
        process::{Command, Stdio},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    const EXTERNAL: f64 = 650.;
    const LOCAL: f64 = 1350.;
    const SECOND: f64 = 950.;
    const HELPER: f64 = 2050.;

    struct Tone {
        _stream: cpal::Stream,
        played: Arc<AtomicBool>,
        failed: Arc<AtomicBool>,
    }

    fn tone(hz: f64) -> Result<Tone> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No output device")?;
        let config = device.default_output_config()?.config();
        let step = hz * TAU / f64::from(config.sample_rate);
        let channels = usize::from(config.channels);
        let mut phase = 0_f64;
        let played = Arc::new(AtomicBool::new(false));
        let good = played.clone();
        let failed = Arc::new(AtomicBool::new(false));
        let error = failed.clone();
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], _| {
                for frame in out.chunks_exact_mut(channels) {
                    #[allow(clippy::cast_possible_truncation)]
                    frame.fill((phase.sin() * 0.025) as f32);
                    phase = (phase + step) % TAU;
                }
                good.store(true, Ordering::Release);
            },
            move |_| error.store(true, Ordering::Release),
            None,
        )?;
        stream.play()?;
        Ok(Tone {
            _stream: stream,
            played,
            failed,
        })
    }

    impl Tone {
        fn check(&self) -> Result<()> {
            if !self.played.load(Ordering::Acquire) || self.failed.load(Ordering::Acquire) {
                return Err("Output tone did not play reliably".into());
            }
            Ok(())
        }
    }

    // All frequencies have an integer number of cycles in 20 ms.
    fn amplitude(frame: &app_audio::Frame, hz: f64) -> f64 {
        let step = hz * TAU / 48_000.;
        let (mut sin, mut cos) = (0., 0.);
        for (i, pair) in (0_u16..).zip(frame.pcm.as_chunks::<2>().0) {
            let (s, c) = (f64::from(i) * step).sin_cos();
            let value = f64::from(pair[0] + pair[1]);
            sin += value * s;
            cos += value * c;
        }
        sin.hypot(cos) / 960.
    }

    fn measure(window: Option<Window>) -> Result<()> {
        let local = tone(LOCAL)?;
        let (input, mut frames) = app_audio::channel();
        let epoch = Instant::now();
        let now = || u32::try_from(epoch.elapsed().as_micros() * 48 / 1000).unwrap_or_default();
        let windowed = window.is_some();
        let mut capture = match window {
            Some(target) => target.prepare(input, now)?,
            None => Capture::display(input, now)?,
        };
        capture.start()?;
        let start = Instant::now();
        // Display mode excludes the measuring process and its child.
        // Window mode excludes the measuring process and the coordinator.
        println!("ready");
        std::io::stdout().flush()?;
        let helper = if windowed {
            None
        } else {
            Some(Command::new(env::current_exe()?).arg("--helper").spawn()?)
        };
        let mut total = 0;
        let mut external = 0;
        let mut second = 0;
        let mut leaked = 0;
        let mut other = 0;
        while start.elapsed() < Duration::from_secs(2) {
            capture.check()?;
            for frame in frames.ready(now()) {
                total += 1;
                external += i32::from(amplitude(&frame, EXTERNAL) > 0.002);
                second += i32::from(amplitude(&frame, SECOND) > 0.002);
                leaked += i32::from(amplitude(&frame, LOCAL) > 0.002);
                other += i32::from(amplitude(&frame, HELPER) > 0.002);
            }
            thread::sleep(Duration::from_millis(5));
        }
        #[cfg(windows)]
        if windowed {
            platform::verify_closure(&capture)?;
        }
        drop(capture);
        local.check()?;
        if let Some(mut helper) = helper
            && !helper.wait()?.success()
        {
            return Err("The helper could not play its tone".into());
        }
        println!(
            "20 ms frames: {total}, external: {external}, new external: {second}, own: {leaked}, other: {other}"
        );
        if external < 50 || second < 20 || leaked != 0 || other != 0 {
            return Err("Expected both external tones and no other tones".into());
        }
        Ok(())
    }

    pub fn run() -> Result<()> {
        let mut args = env::args_os().skip(1);
        match args.next().as_deref().and_then(|arg| arg.to_str()) {
            Some("--check") => {
                let probe = args.next().unwrap_or(env::current_exe()?.into_os_string());
                let reference = tone(EXTERNAL)?;
                let mut capture = Command::new(probe)
                    .arg("--measure")
                    .stdout(Stdio::piped())
                    .spawn()?;
                let mut output =
                    BufReader::new(capture.stdout.take().ok_or("Missing test output")?).lines();
                if output.next().transpose()?.as_deref() != Some("ready") {
                    capture.wait()?;
                    return Err("Could not start the test capture".into());
                }
                let extra = Command::new(env::current_exe()?).arg("--second").status()?;
                let status = capture.wait()?;
                reference.check()?;
                for line in output {
                    println!("{}", line?);
                }
                if !status.success() || !extra.success() {
                    return Err("Display audio isolation check failed".into());
                }
                Ok(())
            }
            Some("--measure") => measure(None),
            #[cfg(windows)]
            Some("--check-window") => platform::check(),
            #[cfg(windows)]
            Some("--window-source") => platform::source(),
            #[cfg(windows)]
            Some("--measure-window") => {
                let id = args.next().ok_or("Missing window ID")?;
                let name = env::current_exe()?;
                let name = name
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or("Missing application name")?;
                let id = id.to_str().ok_or("Invalid window ID")?;
                let target = Window::resolve(id, name).ok_or("Missing window owner")?;
                if !target.matches(id, name) || target.matches(id, "Another application") {
                    return Err("Window identity check failed".into());
                }
                measure(Some(target.clone()))?;
                let (input, _frames) = app_audio::channel();
                if target.matches(id, name)
                    || !matches!(
                        target.prepare(input, || 0),
                        Err(ss_audio::platform::share::Error::SourceLost)
                    )
                {
                    return Err("The closed window retained its audio grant".into());
                }
                Ok(())
            }
            Some(mode @ ("--second" | "--helper")) => {
                let sound = tone(if mode == "--second" { SECOND } else { HELPER })?;
                thread::sleep(Duration::from_millis(1200));
                sound.check()
            }
            _ => Err("Use --check to play test tones and check computer audio in memory".into()),
        }
    }
}
