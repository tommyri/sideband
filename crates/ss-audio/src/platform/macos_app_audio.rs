//! One-shot macOS window audio. Resolve only the chosen window's owner.
//! A display cannot borrow a window grant or select an unrelated process.

mod tap;

use crate::app_audio::Input;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication};
use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType};
use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowOwnerPID};
use objc2_foundation::{NSBundle, NSDate, NSString, ns_string};
use std::time::{Duration, Instant};

/// Local, intentionally identity-free reasons to continue with video only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// This OS or application bundle cannot request process audio.
    #[error("application audio capture is unavailable")]
    Unavailable,
    /// The operating system reported a permission error.
    #[error("access to shared sound was denied")]
    Denied,
    /// The publisher cannot send sound in this voice room.
    #[error("sharing sound is restricted")]
    Restricted,
    /// The chosen application or window no longer matches.
    #[error("the selected audio source is unavailable")]
    SourceLost,
    /// The private tap did not start or stopped working.
    #[error("application audio capture failed")]
    Capture,
    /// The device did not supply the required stream format.
    #[error("unsupported application audio format")]
    Format,
}

/// An application instance bound to the visual source. Consumed on start.
/// Keep this in the native picker registry. Only the label goes to the UI.
#[derive(Clone)]
pub struct Target {
    app: Retained<NSRunningApplication>,
    launch: Retained<NSDate>,
    pid: i32,
    object: u32,
    window: u32,
}

/// A private tap. Drop on source loss, cancellation or publication end.
pub struct Capture {
    target: Target,
    stream: Option<tap::Stream>,
    next_check: Instant,
}

impl Target {
    /// Resolve a single window to the owning application, including its other
    /// windows. A missing owner is never an invitation to record the display.
    pub fn for_window(window: u32) -> Option<Self> {
        if !objc2::available!(macos = 14.2) || !has_usage_description() {
            return None;
        }
        let pid = window_owner(window)?;
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
        if app.isTerminated() || app.activationPolicy() != NSApplicationActivationPolicy::Regular {
            return None;
        }
        if app.processIdentifier() != pid {
            return None;
        }
        let bundle = app.bundleIdentifier()?.to_string();
        let own = NSRunningApplication::currentApplication()
            .bundleIdentifier()
            .map(|s| s.to_string());
        if !eligible(pid, &bundle, own.as_deref()) {
            return None;
        }
        let launch = app.launchDate()?;
        let object = tap::process_object(pid)?;
        Some(Self {
            app,
            launch,
            pid,
            object,
            window,
        })
    }

    /// Refuse to grant audio to an owner that differs from the picker label.
    #[must_use]
    pub fn has_name(&self, name: &str) -> bool {
        !name.is_empty()
            && self
                .app
                .localizedName()
                .is_some_and(|current| current.to_string() == name)
    }

    /// Bind to the same window and process instance when Share is pressed.
    #[must_use]
    pub fn matches(&self, window: u32) -> bool {
        self.window == window && self.valid()
    }

    fn valid(&self) -> bool {
        objc2::rc::autoreleasepool(|_| {
            !self.app.isTerminated()
                && window_owner(self.window) == Some(self.pid)
                && NSRunningApplication::runningApplicationWithProcessIdentifier(self.pid)
                    .is_some_and(|current| {
                        current == self.app && current.launchDate().as_ref() == Some(&self.launch)
                    })
                && tap::process_object(self.pid) == Some(self.object)
        })
    }

    /// Prepare a stopped tap only after Share with sound enabled. The clock returns the
    /// screen's current wrapping 48 kHz position. No samples are queued yet.
    pub fn prepare(self, input: Input, clock: impl FnOnce() -> u32) -> Result<Capture, Error> {
        if !has_usage_description() {
            return Err(Error::Unavailable);
        }
        if !self.valid() {
            return Err(Error::SourceLost);
        }
        let stream = tap::Stream::open(self.object, input, clock)?;
        Ok(Capture {
            target: self,
            stream: Some(stream),
            next_check: Instant::now(),
        })
    }
}

impl Capture {
    /// Start only once the server confirms this publication. Revalidate
    /// both before and after a potentially blocking permission request.
    pub fn start(&mut self) -> Result<(), Error> {
        self.next_check = Instant::now();
        self.check()?;
        let mut stream = self.stream.take().ok_or(Error::SourceLost)?;
        stream.start()?;
        self.stream = Some(stream);
        self.next_check = Instant::now();
        self.check()
    }

    /// Revalidate on the worker before sending, including after a route or
    /// process change. A failed check ends this capture permanently.
    pub fn check(&mut self) -> Result<(), Error> {
        let stream = self.stream.as_ref().ok_or(Error::SourceLost)?;
        let mut result = stream.check();
        // Keep app/window lookups off the device callback and out of the
        // steady 10 ms worker loop. The tap itself is bound to one object.
        if result.is_ok() && Instant::now() >= self.next_check {
            result = if self.target.valid() {
                stream.check_format()
            } else {
                Err(Error::SourceLost)
            };
            self.next_check = Instant::now() + Duration::from_millis(200);
        }
        if result.is_err() {
            self.stream = None;
        }
        result
    }
}

fn eligible(pid: i32, bundle: &str, own: Option<&str>) -> bool {
    let Ok(pid) = u32::try_from(pid) else {
        return false;
    };
    let belongs_to = |id: &str| {
        bundle == id
            || bundle
                .strip_prefix(id)
                .is_some_and(|suffix| suffix.starts_with('.'))
    };
    pid > 0
        && pid != std::process::id()
        && !bundle.is_empty()
        && !belongs_to("com.socialspeak.desktop")
        && !own.is_some_and(belongs_to)
}

fn has_usage_description() -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("NSAudioCaptureUsageDescription"))
        .is_some_and(|v| {
            v.downcast_ref::<NSString>()
                .is_some_and(|s| !s.to_string().trim().is_empty())
        })
}

fn window_owner(window: u32) -> Option<i32> {
    if window == 0 {
        return None;
    }
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window)?;
    if list.len() != 1 {
        return None;
    }
    // SAFETY: Core Graphics returns a CFArray of window dictionaries keyed
    // by CFString. Keep values untyped until the PID's type has been checked.
    let owner = unsafe {
        let item = list.cast_unchecked::<CFType>().get(0)?;
        item.downcast_ref::<CFDictionary>()?
            .cast_unchecked::<CFString, CFType>()
            .get(kCGWindowOwnerPID)?
    };
    owner.downcast_ref::<CFNumber>()?.as_i32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_helpers_and_ambiguous_targets_are_ineligible() {
        let pid = i32::try_from(std::process::id()).unwrap();
        assert!(!eligible(pid, "com.example.Game", None));
        let other = pid + 1;
        assert!(!eligible(0, "com.example.Game", None));
        assert!(!eligible(-1, "com.example.Game", None));
        assert!(!eligible(other, "", None));
        assert!(!eligible(other, "com.socialspeak.desktop", None));
        assert!(!eligible(other, "com.socialspeak.desktop.helper", None));
        assert!(!eligible(
            other,
            "com.test.build.helper",
            Some("com.test.build")
        ));
        assert!(eligible(other, "com.example.Game", Some("com.test.build")));
        assert!(Target::for_window(0).is_none());
    }
}
