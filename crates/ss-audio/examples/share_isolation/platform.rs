//! Windows-only test harness. The selected process and the measuring
//! process must be siblings, otherwise process-tree inclusion is unsafe.
use super::{Capture, EXTERNAL, HELPER, Result, tone};
use ss_audio::platform::share::Error;
use std::{
    env,
    io::{self, BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
    },
    core::w,
};

pub(super) fn check() -> Result<()> {
    let unrelated = tone(HELPER)?;
    let mut source = Command::new(env::current_exe()?)
        .arg("--window-source")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = coordinate(&mut source);
    // EOF releases the source, including if capture failed to initialize.
    let status = source.wait()?;
    result?;
    unrelated.check()?;
    if !status.success() {
        return Err("The window source failed".into());
    }
    Ok(())
}

fn coordinate(source: &mut Child) -> Result<()> {
    let mut id = String::new();
    BufReader::new(source.stdout.take().ok_or("Missing window output")?).read_line(&mut id)?;
    let input = source.stdin.as_mut().ok_or("Missing window input")?;
    let mut capture = Command::new(env::current_exe()?)
        .args(["--measure-window", id.trim()])
        .stdout(Stdio::piped())
        .spawn()?;
    let output = BufReader::new(capture.stdout.take().ok_or("Missing capture output")?);
    for line in output.lines() {
        match line?.as_str() {
            "ready" => writeln!(input, "launch")?,
            "measured" => writeln!(input, "close")?,
            result => println!("{result}"),
        }
    }
    if !capture.wait()?.success() {
        return Err("Window audio isolation check failed".into());
    }
    Ok(())
}

#[allow(
    unsafe_code,
    reason = "Create and destroy a private test HWND on this thread"
)]
pub(super) fn source() -> Result<()> {
    let sound = tone(EXTERNAL)?;
    // SAFETY: use a predefined window class and static UTF-16 strings.
    // No callback or application pointer. A message-only HWND stays hidden.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Sideband audio check"),
            WINDOW_STYLE::default(),
            0,
            0,
            1,
            1,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?
    };
    println!("window:{}", window.0.addr());
    io::stdout().flush()?;
    let mut instructions = io::stdin().lock().lines();
    if instructions.next().transpose()?.as_deref() != Some("launch") {
        return Err("Capture did not start".into());
    }
    let child = Command::new(env::current_exe()?)
        .arg("--second")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    if !child.success() || instructions.next().transpose()?.as_deref() != Some("close") {
        return Err("Could not complete the window measurement".into());
    }
    // SAFETY: this thread owns the original window and destroys it once.
    unsafe { DestroyWindow(window)? };
    // Keep both the process and its sound alive until the observer finishes.
    // Process exit alone would mask a missing window-closure check.
    if instructions.next().transpose()?.is_some() {
        return Err("Unexpected command after closure".into());
    }
    sound.check()
}

pub(super) fn verify_closure(capture: &Capture) -> Result<()> {
    println!("measured");
    io::stdout().flush()?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match capture.check() {
            Err(Error::SourceLost) => return Ok(()),
            Err(error) => return Err(error.into()),
            Ok(()) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            Ok(()) => return Err("Closing the window did not revoke capture".into()),
        }
    }
}
