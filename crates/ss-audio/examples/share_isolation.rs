//! Opt-in check for display sound. Two external tones should arrive, one
//! starting during capture. The capturing app and a newly launched child
//! should both be silent. Keep only tone scores, never audio.
//!
//! On Windows run:
//! cargo run -p ss-audio --features share-audio --example share_isolation -- --check
//! On macOS use distinct app bundles as described in T-196.

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    probe::run()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("This test requires Windows or macOS.");
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod probe {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use ss_audio::{app_audio, platform::share::Capture};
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

    fn measure() -> Result<()> {
        let local = tone(LOCAL)?;
        let (input, mut frames) = app_audio::channel();
        let epoch = Instant::now();
        let now = || u32::try_from(epoch.elapsed().as_micros() * 48 / 1000).unwrap_or_default();
        let mut capture = Capture::display(input, now)?;
        capture.start()?;
        let start = Instant::now();
        // The parent launches an independent new audio source. Start a
        // child too, after the initial capture scope has been established.
        println!("ready");
        std::io::stdout().flush()?;
        let mut helper = Command::new(env::current_exe()?).arg("--helper").spawn()?;
        let mut total = 0;
        let mut external = 0;
        let mut second = 0;
        let mut leaked = 0;
        let mut child = 0;
        while start.elapsed() < Duration::from_secs(2) {
            capture.check()?;
            for frame in frames.ready(now()) {
                total += 1;
                external += i32::from(amplitude(&frame, EXTERNAL) > 0.002);
                second += i32::from(amplitude(&frame, SECOND) > 0.002);
                leaked += i32::from(amplitude(&frame, LOCAL) > 0.002);
                child += i32::from(amplitude(&frame, HELPER) > 0.002);
            }
            thread::sleep(Duration::from_millis(5));
        }
        drop(capture);
        local.check()?;
        if !helper.wait()?.success() {
            return Err("The helper could not play its tone".into());
        }
        println!(
            "20 ms frames: {total}, external: {external}, new external: {second}, own: {leaked}, helper: {child}"
        );
        if external < 50 || second < 20 || leaked != 0 || child != 0 {
            return Err("Expected both external tones and no local or helper tone".into());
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
            Some("--measure") => measure(),
            Some(mode @ ("--second" | "--helper")) => {
                let sound = tone(if mode == "--second" { SECOND } else { HELPER })?;
                thread::sleep(Duration::from_millis(1200));
                sound.check()
            }
            _ => Err("Use --check to play test tones and check computer audio in memory".into()),
        }
    }
}
