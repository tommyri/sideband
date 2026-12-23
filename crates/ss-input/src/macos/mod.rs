//! Listen-only macOS push-to-talk. Input Monitoring is requested only by
//! start/capture; capability queries never prompt. Recheck on app focus.
//! A dedicated thread owns the tap, state machine, timer, and user handler.
//! Secure input pauses a running listener; losing the permission stops it.
mod keys;
mod native;

use crate::{
    Binding, CaptureSession, Code, Error, InputEvent, Permission, PttStateMachine,
    listener::{Caps, Handle, Handler, Listener, ListenerControl},
};
use objc2_core_graphics::CGEventType;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread::{self, JoinHandle, ThreadId},
    time::{Duration, Instant},
};

/// Native macOS input listener. Clones share one running/capture reservation.
#[derive(Clone, Default)]
pub struct MacListener {
    shared: Arc<Shared>,
}
#[derive(Default)]
struct Shared {
    usage: Mutex<Option<Usage>>,
    cancelled: AtomicBool,
}
#[derive(Clone, Copy)]
enum Usage {
    Running,
    Capture,
}
struct Lease {
    shared: Arc<Shared>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Ok(mut usage) = self.shared.usage.lock() {
            *usage = None;
        }
    }
}
impl MacListener {
    /// Construct without opening a tap or prompting for permission.
    pub fn new() -> Self {
        Self::default()
    }
    fn reserve(&self, mode: Usage) -> Result<Arc<Lease>, Error> {
        let mut usage = self.shared.usage.lock()?;
        match *usage {
            Some(Usage::Running) => return Err(Error::AlreadyRunning),
            Some(Usage::Capture) => return Err(Error::CaptureInProgress),
            None => {}
        }
        *usage = Some(mode);
        Ok(Arc::new(Lease {
            shared: Arc::clone(&self.shared),
        }))
    }
}
impl Listener for MacListener {
    fn backend_name(&self) -> &'static str {
        "macOS CGEventTap"
    }

    fn capabilities(&self) -> Caps {
        let mut caps = Caps { mouse_buttons: true, passthrough: true,
            needs_permission: (!native::permitted()).then_some(Permission::InputMonitoring),
            binding_set_by_system: false,
            limitations: vec!["Secure input suspends global push-to-talk. Fn and media keys are not bindable; Caps Lock follows its locked state.".into()] };
        if native::secure_input() {
            caps.limitations.push("Secure input is currently active. Leave the secure field before starting push-to-talk.".into());
        }
        caps
    }
    fn start(&self, handler: Handler) -> Result<Handle, Error> {
        let lease = self.reserve(Usage::Running)?;
        native::require_permission()?;
        let worker = Worker::spawn(
            Session::Running {
                machine: PttStateMachine::new(Vec::new()),
                handler,
            },
            Arc::clone(&lease),
        )?;
        Ok(Handle::new(Box::new(Control {
            worker,
            lease: Mutex::new(Some(lease)),
        })))
    }
    fn capture_gesture(&self, timeout: Duration) -> Result<Binding, Error> {
        let lease = self.reserve(Usage::Capture)?;
        if self.shared.cancelled.swap(false, Ordering::AcqRel) {
            return Err(Error::CaptureCancelled);
        }
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(Error::CaptureTimeout)?;
        if timeout.is_zero() {
            return Err(Error::CaptureTimeout);
        }
        native::require_permission()?;
        let (tx, rx) = mpsc::sync_channel(1);
        let worker = Worker::spawn(
            Session::Capture {
                session: CaptureSession::new(true),
                result: tx,
                deadline,
            },
            lease,
        )?;
        let result = rx.recv().unwrap_or_else(|_| Err(worker.failure()));
        worker.stop()?;
        self.shared.cancelled.store(false, Ordering::Release);
        result
    }
    fn cancel_capture(&self) -> Result<(), Error> {
        self.shared.cancelled.store(true, Ordering::Release);
        Ok(())
    }
}

#[derive(Default)]
struct Health {
    stop: AtomicBool,
    /// Secure input is on. The loop keeps running and discards input.
    paused: AtomicBool,
    error: Mutex<Option<Error>>,
}
struct Worker {
    commands: Sender<Request>,
    health: Arc<Health>,
    thread_id: ThreadId,
    join: Mutex<Option<JoinHandle<()>>>,
}
struct Control {
    worker: Worker,
    lease: Mutex<Option<Arc<Lease>>>,
}
enum Command {
    Bindings(Vec<Binding>),
    Delay(Duration),
    Release,
}
struct Request {
    command: Command,
    response: SyncSender<Result<(), Error>>,
}
impl Worker {
    fn spawn(mut session: Session, lease: Arc<Lease>) -> Result<Self, Error> {
        let (commands, receiver) = mpsc::channel();
        let (ready, initialized) = mpsc::sync_channel(1);
        let health = Arc::new(Health::default());
        let worker_health = Arc::clone(&health);
        let join = thread::Builder::new()
            .name("ss-input-macos".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut tap = match native::Tap::open() {
                        Ok(tap) => tap,
                        Err(error) => {
                            let _ = ready.send(Err(error.clone()));
                            return Err(error);
                        }
                    };
                    if ready.send(Ok(())).is_err() {
                        return Ok(());
                    }
                    let result = run(
                        &mut tap,
                        &mut session,
                        &receiver,
                        &worker_health,
                        &lease.shared,
                    );
                    session.close(result.clone());
                    result
                }))
                .unwrap_or_else(|_| Err(Error::Unavailable("input handler panicked".into())));
                if let Err(error) = result
                    && let Ok(mut current) = worker_health.error.lock()
                {
                    *current = Some(error);
                }
                worker_health.stop.store(true, Ordering::Release);
            })
            .map_err(|error| Error::Unavailable(error.to_string()))?;
        let worker = Self {
            commands,
            health,
            thread_id: join.thread().id(),
            join: Mutex::new(Some(join)),
        };
        initialized.recv().unwrap_or_else(|_| {
            Err(Error::Unavailable(
                "input thread stopped during startup".into(),
            ))
        })?;
        Ok(worker)
    }
    fn failure(&self) -> Error {
        self.health
            .error
            .lock()
            .ok()
            .and_then(|error| error.clone())
            .unwrap_or(Error::NotRunning)
    }
    /// Whether the loop still runs, paused or not.
    fn alive(&self) -> Result<(), Error> {
        if let Some(error) = self.health.error.lock()?.clone() {
            return Err(error);
        }
        if self.health.stop.load(Ordering::Acquire) {
            return Err(Error::NotRunning);
        }
        Ok(())
    }
    /// [`Error::SecureInput`] is temporary: it clears when the pause ends.
    /// Any other error means the listener has stopped.
    fn status(&self) -> Result<(), Error> {
        self.alive()?;
        if self.health.paused.load(Ordering::Acquire) {
            return Err(Error::SecureInput);
        }
        Ok(())
    }
    fn command(&self, command: Command) -> Result<(), Error> {
        if thread::current().id() == self.thread_id {
            return Err(Error::ReentrantControl);
        }
        self.alive()?;
        let (response, result) = mpsc::sync_channel(1);
        self.commands
            .send(Request { command, response })
            .map_err(|_| self.failure())?;
        result.recv().unwrap_or_else(|_| Err(self.failure()))
    }
    fn stop(&self) -> Result<(), Error> {
        self.health.stop.store(true, Ordering::Release);
        // A handler may drop its own handle: ask the loop to exit, never join self.
        if thread::current().id() != self.thread_id
            && let Some(join) = self.join.lock()?.take()
        {
            join.join()
                .map_err(|_| Error::Unavailable("input thread panicked".into()))?;
        }
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
impl ListenerControl for Control {
    fn status(&self) -> Result<(), Error> {
        self.worker.status()
    }
    fn update_bindings(&self, bindings: &[Binding]) -> Result<(), Error> {
        self.worker.command(Command::Bindings(bindings.to_vec()))
    }
    fn set_release_delay(&self, delay: Duration) -> Result<(), Error> {
        self.worker.command(Command::Delay(delay))
    }
    fn force_release(&self) -> Result<(), Error> {
        self.worker.command(Command::Release)
    }
    fn stop(&self) -> Result<(), Error> {
        self.worker.stop()?;
        self.lease.lock()?.take();
        Ok(())
    }
}

enum Session {
    Running {
        machine: PttStateMachine,
        handler: Handler,
    },
    Capture {
        session: CaptureSession,
        result: SyncSender<Result<Binding, Error>>,
        deadline: Instant,
    },
}
impl Session {
    fn event(&mut self, event: InputEvent, now: Instant) -> bool {
        match self {
            Self::Running { machine, handler } => {
                for edge in machine.handle(event, now) {
                    handler(edge);
                }
                false
            }
            Self::Capture {
                session, result, ..
            } => {
                if let Some(binding) = session.push(event) {
                    let _ = result.try_send(Ok(binding));
                    true
                } else {
                    false
                }
            }
        }
    }
    fn release(&mut self) {
        match self {
            Self::Running { machine, handler } => {
                if let Some(edge) = machine.force_release() {
                    handler(edge);
                }
            }
            Self::Capture { session, .. } => *session = CaptureSession::new(true),
        }
    }
    /// Input held since before the listener could see it stays silent until
    /// it is released and pressed again.
    fn hold_back(&mut self, event: InputEvent) {
        if let Self::Running { machine, .. } = self {
            machine.suppress(event);
        }
    }
    fn check_held(
        &mut self,
        decoder: &mut keys::Decoder,
        now: Instant,
        key_down: impl FnMut(u16) -> bool,
        mouse_down: impl FnMut(u8) -> bool,
    ) {
        // A periodic check must never manufacture a captured shortcut.
        if let Self::Running { machine, handler } = self {
            decoder.reconcile(key_down, mouse_down, |event| {
                if let Some(edge) = machine.repair_release(event, now) {
                    handler(edge);
                }
            });
        }
    }
    fn close(&mut self, error: Result<(), Error>) {
        self.release();
        if let Self::Capture { result, .. } = self {
            let _ = result.try_send(Err(error.err().unwrap_or(Error::CaptureCancelled)));
        }
    }
    fn command(&mut self, command: Command, now: Instant) -> Result<(), Error> {
        let Self::Running { machine, handler } = self else {
            return Err(Error::NotRunning);
        };
        let edges = match command {
            Command::Bindings(bindings) => machine.update_bindings(bindings, now),
            Command::Delay(delay) => machine.set_release_delay(delay, now),
            Command::Release => machine.force_release().into_iter().collect(),
        };
        for edge in edges {
            handler(edge);
        }
        Ok(())
    }
}
/// What the listener loop reads from macOS, so tests can script it.
trait Source {
    fn permitted(&self) -> bool;
    fn secure_input(&self) -> bool;
    /// Wait briefly for input, then queue what arrived.
    fn poll(&mut self);
    fn next(&mut self) -> Option<native::Raw>;
    /// Whether the queue dropped input since the last check.
    fn overflowed(&mut self) -> bool;
    fn enable(&self);
    fn key_down(&self, code: u16) -> bool;
    fn mouse_down(&self, button: u8) -> bool;
    fn discard(&mut self) {
        while self.next().is_some() {}
    }
}
fn run(
    tap: &mut impl Source,
    session: &mut Session,
    commands: &Receiver<Request>,
    health: &Health,
    shared: &Shared,
) -> Result<(), Error> {
    let mut decoder = keys::Decoder::default();
    let mut last_health = Instant::now();
    while !health.stop.load(Ordering::Acquire) {
        while let Ok(request) = commands.try_recv() {
            let result = session.command(request.command, Instant::now());
            let _ = request.response.send(result);
        }
        let now = Instant::now();
        if let Session::Capture { deadline, .. } = session {
            if shared.cancelled.load(Ordering::Acquire) {
                return Err(Error::CaptureCancelled);
            }
            if now >= *deadline {
                return Err(Error::CaptureTimeout);
            }
        }
        let check_due = now.duration_since(last_health) >= Duration::from_millis(250);
        if check_due {
            if !tap.permitted() {
                return Err(native::permission_error());
            }
            last_health = now;
        }
        // Cheap enough for every pass, so the microphone closes at once.
        if tap.secure_input() {
            if matches!(session, Session::Capture { .. }) {
                return Err(Error::SecureInput);
            }
            // Set before the release edge, so its receiver can see why.
            if !health.paused.swap(true, Ordering::AcqRel) {
                session.release();
                tracing::debug!("secure input paused the input listener");
            }
            tap.poll();
            tap.overflowed();
            tap.discard();
            continue;
        }
        if health.paused.load(Ordering::Acquire) {
            resume(tap, session, &mut decoder);
            health.paused.store(false, Ordering::Release);
            tracing::debug!("the input listener resumed after secure input");
        }
        if let Session::Running { machine, handler } = session
            && let Some(edge) = machine.poll(now)
        {
            handler(edge);
        }
        tap.poll();
        if tap.overflowed() {
            recover(tap, session, &mut decoder)?;
        }
        while let Some(raw) = tap.next() {
            if matches!(
                raw.kind,
                CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
            ) {
                recover(tap, session, &mut decoder)?;
                break;
            }
            if health.stop.load(Ordering::Acquire) {
                return Ok(());
            }
            if process_raw(session, &mut decoder, raw) {
                return Ok(());
            }
        }
        // Drain observed releases first so they keep their normal delay.
        // Sleep or unplug can lose an up without disabling the tap.
        if check_due {
            session.check_held(
                &mut decoder,
                Instant::now(),
                |code| tap.key_down(code),
                |button| tap.mouse_down(button),
            );
        }
    }
    Ok(())
}
/// Listen again after secure input. The pause hid every release and press, so
/// repair the releases and let only a fresh press open the microphone.
fn resume(tap: &mut impl Source, session: &mut Session, decoder: &mut keys::Decoder) {
    session.check_held(
        decoder,
        Instant::now(),
        |code| tap.key_down(code),
        |button| tap.mouse_down(button),
    );
    decoder.resumed = true;
    // macOS may have disabled the tap, and that notice was discarded.
    tap.enable();
}
fn recover(
    tap: &mut impl Source,
    session: &mut Session,
    decoder: &mut keys::Decoder,
) -> Result<(), Error> {
    session.release();
    tap.discard();
    if matches!(session, Session::Capture { .. }) {
        return Err(Error::CaptureCancelled);
    }
    if !tap.permitted() {
        return Err(native::permission_error());
    }
    session.check_held(
        decoder,
        Instant::now(),
        |code| tap.key_down(code),
        |button| tap.mouse_down(button),
    );
    tap.enable();
    Ok(())
}

fn process_raw(session: &mut Session, decoder: &mut keys::Decoder, raw: native::Raw) -> bool {
    let mut captured = false;
    // Every event lists the modifiers that are down. On the first one after a
    // pause, only the modifier it reports can be a fresh press.
    let resumed = std::mem::take(&mut decoder.resumed);
    let changed = (raw.kind == CGEventType::FlagsChanged)
        .then(|| u16::try_from(raw.code).ok().and_then(keys::key))
        .flatten();
    decoder.modifiers(raw.flags, |event| match event {
        InputEvent::Key {
            code,
            pressed: true,
        } if resumed && changed != Some(code) => session.hold_back(event),
        _ => captured |= session.event(event, raw.at),
    });
    let event = match raw.kind {
        CGEventType::KeyDown if !raw.repeat => u16::try_from(raw.code)
            .ok()
            .and_then(|code| decoder.key(code, true)),
        CGEventType::KeyUp => u16::try_from(raw.code)
            .ok()
            .and_then(|code| decoder.key(code, false)),
        CGEventType::FlagsChanged
            if keys::key(u16::try_from(raw.code).unwrap_or(u16::MAX)) == Some(Code::CapsLock) =>
        {
            decoder.key(57, raw.flags & (1 << 16) != 0)
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            decoder.mouse(raw.code, true)
        }
        CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp => {
            decoder.mouse(raw.code, false)
        }
        _ => None,
    };
    if let Some(event) = event {
        captured |= session.event(event, raw.at);
    }

    captured
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEBOUNCE, ModifierSet, MouseButton, PttEvent};
    use std::{
        cell::Cell,
        collections::{HashSet, VecDeque},
        rc::Rc,
    };

    fn running(binding: Binding) -> (Session, Receiver<PttEvent>) {
        let (tx, rx) = mpsc::channel();
        (
            Session::Running {
                machine: PttStateMachine::with_release_delay(vec![binding], Duration::ZERO),
                handler: Box::new(move |edge| {
                    tx.send(edge).unwrap();
                }),
            },
            rx,
        )
    }
    fn raw(kind: CGEventType, code: i64, flags: u64, at: Instant) -> native::Raw {
        native::Raw {
            kind,
            code,
            flags,
            repeat: false,
            at,
        }
    }
    fn poll(session: &mut Session, at: Instant) {
        if let Session::Running { machine, handler } = session
            && let Some(edge) = machine.poll(at)
        {
            handler(edge);
        }
    }

    #[test]
    fn f13_and_mouse4_follow_the_shared_debounce_and_release_contract() {
        for (binding, down, up, code) in [
            (
                Binding::key(Code::F13),
                CGEventType::KeyDown,
                CGEventType::KeyUp,
                105,
            ),
            (
                Binding::mouse(MouseButton::Mouse4),
                CGEventType::OtherMouseDown,
                CGEventType::OtherMouseUp,
                3,
            ),
        ] {
            let (mut session, events) = running(binding);
            let mut decoder = keys::Decoder::default();
            let now = Instant::now();
            assert!(!process_raw(
                &mut session,
                &mut decoder,
                raw(down, code, 0, now)
            ));
            assert_eq!(events.try_recv().unwrap(), PttEvent::Pressed);
            process_raw(&mut session, &mut decoder, raw(up, code, 0, now));
            poll(
                &mut session,
                now + DEBOUNCE.saturating_sub(Duration::from_nanos(1)),
            );
            assert!(events.try_recv().is_err());
            poll(&mut session, now + DEBOUNCE);
            assert_eq!(events.try_recv().unwrap(), PttEvent::Released);
        }
    }
    #[test]
    fn physical_checks_repair_a_lost_release_without_waiting_for_the_tap_to_fail() {
        for (binding, down, up, code) in [
            (
                Binding::key(Code::F13),
                CGEventType::KeyDown,
                CGEventType::KeyUp,
                105,
            ),
            (
                Binding::mouse(MouseButton::Mouse4),
                CGEventType::OtherMouseDown,
                CGEventType::OtherMouseUp,
                3,
            ),
        ] {
            let (mut session, events) = running(binding);
            let mut decoder = keys::Decoder::default();
            let now = Instant::now();
            process_raw(&mut session, &mut decoder, raw(down, code, 0, now));
            assert_eq!(events.try_recv(), Ok(PttEvent::Pressed));
            session.check_held(&mut decoder, now, |_| true, |_| true);
            assert!(events.try_recv().is_err());

            // The keyboard or mouse disappeared while the binding was down.
            let wake = now + Duration::from_secs(1);
            session.check_held(&mut decoder, wake, |_| false, |_| false);
            assert_eq!(events.try_recv(), Ok(PttEvent::Released));
            session.check_held(&mut decoder, wake, |_| false, |_| false);
            process_raw(&mut session, &mut decoder, raw(up, code, 0, wake));
            poll(&mut session, wake + DEBOUNCE);
            assert!(events.try_recv().is_err());

            process_raw(
                &mut session,
                &mut decoder,
                raw(down, code, 0, wake + DEBOUNCE),
            );
            assert_eq!(events.try_recv(), Ok(PttEvent::Pressed));
        }
    }

    #[test]
    fn repeat_cannot_reopen_after_force_release_and_recovery_repairs_lost_up() {
        let (mut session, events) = running(Binding::key(Code::F13));
        let mut decoder = keys::Decoder::default();
        let now = Instant::now();
        process_raw(
            &mut session,
            &mut decoder,
            raw(CGEventType::KeyDown, 105, 0, now),
        );
        assert_eq!(events.try_recv().unwrap(), PttEvent::Pressed);
        session.release();
        assert_eq!(events.try_recv().unwrap(), PttEvent::Released);
        let mut repeat = raw(CGEventType::KeyDown, 105, 0, now);
        repeat.repeat = true;
        process_raw(&mut session, &mut decoder, repeat);
        assert!(events.try_recv().is_err());
        session.check_held(&mut decoder, now, |_| true, |_| true);
        process_raw(
            &mut session,
            &mut decoder,
            raw(CGEventType::KeyDown, 105, 0, now),
        );
        assert!(events.try_recv().is_err());
        session.check_held(&mut decoder, now, |_| false, |_| false);
        process_raw(
            &mut session,
            &mut decoder,
            raw(CGEventType::KeyDown, 105, 0, now),
        );
        assert_eq!(events.try_recv().unwrap(), PttEvent::Pressed);
        session.close(Err(native::permission_error()));
        assert_eq!(events.try_recv().unwrap(), PttEvent::Released);
        session.close(Ok(()));
        assert!(events.try_recv().is_err());
    }
    #[test]
    fn capture_includes_modifier_held_before_the_tap_started() {
        let (result, rx) = mpsc::sync_channel(1);
        let mut session = Session::Capture {
            session: CaptureSession::new(true),
            result,
            deadline: Instant::now() + Duration::from_secs(1),
        };
        let mut decoder = keys::Decoder::default();
        assert!(process_raw(
            &mut session,
            &mut decoder,
            raw(CGEventType::KeyDown, 105, (1 << 18) | 1, Instant::now())
        ));
        assert_eq!(
            rx.recv().unwrap().unwrap(),
            Binding::key(Code::F13).with_modifiers(ModifierSet::CTRL)
        );
    }
    #[test]
    fn modifier_capture_completes_on_release() {
        let (result, rx) = mpsc::sync_channel(1);
        let mut session = Session::Capture {
            session: CaptureSession::new(true),
            result,
            deadline: Instant::now() + Duration::from_secs(1),
        };
        let mut decoder = keys::Decoder::default();
        let now = Instant::now();
        assert!(!process_raw(
            &mut session,
            &mut decoder,
            raw(CGEventType::FlagsChanged, 54, (1 << 20) | 0x10, now)
        ));
        assert!(process_raw(
            &mut session,
            &mut decoder,
            raw(CGEventType::FlagsChanged, 54, 0, now)
        ));
        assert_eq!(rx.recv().unwrap().unwrap(), Binding::key(Code::MetaRight));
    }
    #[test]
    fn reservations_and_pre_cancel_do_not_open_native_taps() {
        let listener = MacListener::new();
        let lease = listener.reserve(Usage::Running).unwrap();
        assert!(matches!(
            listener.reserve(Usage::Capture),
            Err(Error::AlreadyRunning)
        ));
        drop(lease);
        let lease = listener.reserve(Usage::Capture).unwrap();
        assert!(matches!(
            listener.reserve(Usage::Running),
            Err(Error::CaptureInProgress)
        ));
        drop(lease);
        listener.cancel_capture().unwrap();
        assert_eq!(
            listener.capture_gesture(Duration::from_secs(1)),
            Err(Error::CaptureCancelled)
        );
        assert_eq!(
            listener.capture_gesture(Duration::ZERO),
            Err(Error::CaptureTimeout)
        );
    }
    #[test]
    fn runtime_failure_and_reentrant_controls_are_reported() {
        let (commands, _rx) = mpsc::channel();
        let health = Arc::new(Health::default());
        let worker = Worker {
            commands,
            health: Arc::clone(&health),
            thread_id: thread::current().id(),
            join: Mutex::new(None),
        };
        assert_eq!(
            worker.command(Command::Release),
            Err(Error::ReentrantControl)
        );
        health.paused.store(true, Ordering::Release);
        assert_eq!(worker.status(), Err(Error::SecureInput));
        assert_eq!(worker.alive(), Ok(()), "a paused listener takes commands");
        *health.error.lock().unwrap() = Some(native::permission_error());
        assert_eq!(worker.status(), Err(native::permission_error()));
    }

    /// A scripted source. Each poll runs the next step, and the loop stops
    /// when the script ends.
    struct Script {
        steps: VecDeque<Step>,
        health: Arc<Health>,
        mac: Mac,
    }
    type Step = Box<dyn FnOnce(&mut Mac)>;
    struct Mac {
        permitted: bool,
        secure: bool,
        overflow: bool,
        enabled: Cell<bool>,
        queue: VecDeque<native::Raw>,
        keys: HashSet<u16>,
        buttons: HashSet<u8>,
    }
    impl Mac {
        fn send(&mut self, kind: CGEventType, code: i64, flags: u64) {
            self.queue.push_back(raw(kind, code, flags, Instant::now()));
        }
        fn repeat(&mut self, code: i64) {
            let mut repeat = raw(CGEventType::KeyDown, code, 0, Instant::now());
            repeat.repeat = true;
            self.queue.push_back(repeat);
        }
    }
    impl Source for Script {
        fn permitted(&self) -> bool {
            self.mac.permitted
        }
        fn secure_input(&self) -> bool {
            self.mac.secure
        }
        fn poll(&mut self) {
            match self.steps.pop_front() {
                Some(step) => step(&mut self.mac),
                None => self.health.stop.store(true, Ordering::Release),
            }
        }
        fn next(&mut self) -> Option<native::Raw> {
            self.mac.queue.pop_front()
        }
        fn overflowed(&mut self) -> bool {
            std::mem::take(&mut self.mac.overflow)
        }
        fn enable(&self) {
            self.mac.enabled.set(true);
        }
        fn key_down(&self, code: u16) -> bool {
            self.mac.keys.contains(&code)
        }
        fn mouse_down(&self, button: u8) -> bool {
            self.mac.buttons.contains(&button)
        }
    }
    /// Longer than the interval between permission and held-key checks.
    const CHECK: Duration = Duration::from_millis(260);

    /// Run the real loop over `steps`, on a Mac with secure input off.
    fn play(session: &mut Session, steps: Vec<Step>) -> Result<(), Error> {
        play_from(session, false, steps)
    }
    fn play_from(session: &mut Session, secure: bool, steps: Vec<Step>) -> Result<(), Error> {
        let (_commands, requests) = mpsc::channel();
        let health = Arc::new(Health::default());
        let mut script = Script {
            steps: steps.into(),
            health: Arc::clone(&health),
            mac: Mac {
                permitted: true,
                secure,
                overflow: false,
                enabled: Cell::new(true),
                queue: VecDeque::new(),
                keys: HashSet::new(),
                buttons: HashSet::new(),
            },
        };
        run(&mut script, session, &requests, &health, &Shared::default())
    }
    fn drain(events: &Receiver<PttEvent>) -> Vec<PttEvent> {
        events.try_iter().collect()
    }

    #[test]
    fn secure_input_releases_at_once_and_resumes_without_a_restart() {
        let (mut session, events) = running(Binding::key(Code::F13));
        let events = Rc::new(events);
        let paused = Rc::clone(&events);
        let resumed = Rc::clone(&events);
        play(
            &mut session,
            vec![
                Box::new(|mac| {
                    mac.keys.insert(105);
                    mac.send(CGEventType::KeyDown, 105, 0);
                }),
                Box::new(|mac| mac.secure = true),
                Box::new(move |mac| {
                    assert_eq!(drain(&paused), [PttEvent::Pressed, PttEvent::Released]);
                    // The up is never delivered. Anything else is discarded,
                    // also when the queue overflows or macOS disables the tap.
                    mac.keys.clear();
                    mac.send(CGEventType::KeyDown, 105, 0);
                    mac.send(CGEventType::TapDisabledByUserInput, 0, 0);
                    mac.overflow = true;
                    mac.enabled.set(false);
                }),
                Box::new(|_| thread::sleep(CHECK)),
                Box::new(|mac| mac.secure = false),
                Box::new(move |mac| {
                    assert_eq!(drain(&resumed), [], "the pause must stay silent");
                    assert!(mac.enabled.get(), "resuming turns the tap on again");
                    mac.send(CGEventType::KeyDown, 105, 0);
                }),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);
    }
    #[test]
    fn a_key_held_through_secure_input_needs_a_fresh_press() {
        let (mut session, events) = running(Binding::key(Code::F13));
        let events = Rc::new(events);
        let held = Rc::clone(&events);
        play(
            &mut session,
            vec![
                Box::new(|mac| {
                    mac.keys.insert(105);
                    mac.send(CGEventType::KeyDown, 105, 0);
                }),
                Box::new(|mac| mac.secure = true),
                Box::new(|mac| mac.secure = false),
                Box::new(|mac| mac.repeat(105)),
                Box::new(|mac| {
                    thread::sleep(CHECK);
                    mac.repeat(105);
                }),
                Box::new(move |mac| {
                    assert_eq!(drain(&held), [PttEvent::Pressed, PttEvent::Released]);
                    // Released and pressed again, so it is still down.
                    mac.send(CGEventType::KeyUp, 105, 0);
                    mac.send(CGEventType::KeyDown, 105, 0);
                }),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);
    }
    #[test]
    fn a_key_first_pressed_during_secure_input_needs_a_fresh_press() {
        let control = (1 << 18) | 1;
        // A modifier shows up in the flags of every later event.
        let (mut session, events) = running(Binding::key(Code::ControlLeft));
        let events = Rc::new(events);
        let held = Rc::clone(&events);
        play(
            &mut session,
            vec![
                Box::new(|mac| mac.secure = true),
                Box::new(|mac| {
                    mac.keys.insert(59);
                }),
                Box::new(|mac| mac.secure = false),
                Box::new(move |mac| mac.send(CGEventType::LeftMouseDown, 0, control)),
                Box::new(move |mac| {
                    assert_eq!(drain(&held), []);
                    mac.keys.clear();
                    mac.send(CGEventType::FlagsChanged, 59, 0);
                    mac.send(CGEventType::FlagsChanged, 59, control);
                }),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);

        // The first event after the pause can itself be the fresh press.
        let (mut session, events) = running(Binding::key(Code::ControlLeft));
        play(
            &mut session,
            vec![
                Box::new(|mac| mac.secure = true),
                Box::new(|mac| mac.secure = false),
                Box::new(move |mac| mac.send(CGEventType::FlagsChanged, 59, control)),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);

        // Another modifier held since the pause does not undo that press.
        let (mut session, events) = running(Binding::key(Code::ControlLeft));
        play(
            &mut session,
            vec![
                Box::new(|mac| mac.secure = true),
                Box::new(|mac| {
                    mac.keys.insert(56);
                }),
                Box::new(|mac| mac.secure = false),
                Box::new(move |mac| {
                    mac.send(CGEventType::FlagsChanged, 59, control | (1 << 17) | 2);
                }),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);

        // An ordinary key only repeats.
        let (mut session, events) = running(Binding::key(Code::F13));
        play(
            &mut session,
            vec![
                Box::new(|mac| mac.secure = true),
                Box::new(|mac| {
                    mac.keys.insert(105);
                }),
                Box::new(|mac| mac.secure = false),
                Box::new(|mac| mac.repeat(105)),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), []);
    }
    #[test]
    fn a_listener_started_during_secure_input_recovers() {
        let (mut session, events) = running(Binding::mouse(MouseButton::Mouse4));
        play_from(
            &mut session,
            true,
            vec![
                Box::new(|mac| {
                    thread::sleep(CHECK);
                    // Mouse input still arrives while keys are withheld.
                    mac.send(CGEventType::OtherMouseDown, 3, 0);
                    mac.send(CGEventType::OtherMouseUp, 3, 0);
                }),
                Box::new(|mac| mac.secure = false),
                Box::new(|mac| mac.send(CGEventType::OtherMouseDown, 3, 0)),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);
    }
    #[test]
    fn a_paused_listener_can_be_stopped() {
        // Sideband stops it when one of its own password fields has focus.
        let (mut session, events) = running(Binding::key(Code::F13));
        assert_eq!(
            play_from(&mut session, true, vec![Box::new(|_| {})]),
            Ok(())
        );
        session.close(Ok(()));
        assert_eq!(drain(&events), []);
    }
    #[test]
    fn losing_permission_stops_the_listener_also_during_secure_input() {
        for secure in [false, true] {
            let (mut session, events) = running(Binding::key(Code::F13));
            let result = play(
                &mut session,
                vec![
                    Box::new(|mac| {
                        mac.keys.insert(105);
                        mac.send(CGEventType::KeyDown, 105, 0);
                    }),
                    Box::new(move |mac| mac.secure = secure),
                    Box::new(|mac| {
                        mac.permitted = false;
                        thread::sleep(CHECK);
                    }),
                    Box::new(|_| {}),
                ],
            );
            assert_eq!(result, Err(native::permission_error()));
            session.close(result);
            assert_eq!(drain(&events), [PttEvent::Pressed, PttEvent::Released]);
        }
    }
    #[test]
    fn a_disabled_tap_that_meets_secure_input_does_not_stop_the_listener() {
        let (mut session, events) = running(Binding::key(Code::F13));
        play(
            &mut session,
            vec![
                Box::new(|mac| {
                    mac.secure = true;
                    mac.enabled.set(false);
                    mac.send(CGEventType::TapDisabledByUserInput, 0, 0);
                }),
                Box::new(|mac| mac.secure = false),
                Box::new(|mac| mac.send(CGEventType::KeyDown, 105, 0)),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);
    }
    #[test]
    fn capture_ends_without_a_shortcut_when_secure_input_starts() {
        let (result, captured) = mpsc::sync_channel(1);
        let mut session = Session::Capture {
            session: CaptureSession::new(true),
            result,
            deadline: Instant::now() + Duration::from_secs(5),
        };
        let ended = play(
            &mut session,
            vec![
                Box::new(|mac| mac.send(CGEventType::FlagsChanged, 59, (1 << 18) | 1)),
                Box::new(|mac| mac.secure = true),
                Box::new(|mac| mac.send(CGEventType::FlagsChanged, 59, 0)),
            ],
        );
        assert_eq!(ended, Err(Error::SecureInput));
        session.close(ended);
        assert_eq!(captured.recv().unwrap(), Err(Error::SecureInput));
    }
}
