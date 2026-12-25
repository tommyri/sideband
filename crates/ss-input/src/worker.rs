//! The worker behind every native listener.
//!
//! One thread per running listener or capture owns the operating system's
//! event source, the press/release state and the user's handler. The backends
//! only implement [`Source`]: they report edges, say when edges were lost, and
//! answer which held inputs are physically up. Commands, sessions, pausing and
//! the recovery of missed releases live here, so they work the same everywhere.
//!
//! The worker only emits edges. The desktop app sets the release delay here to
//! zero and lets the voice session keep transmitting for the configured delay
//! after [`PttEvent::Released`], also when the release was missed.
//!
//! A microphone left open is the worst outcome. When the worker is unsure
//! whether an input is still held, it releases and waits for a fresh press.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread::{self, JoinHandle, ThreadId},
    time::{Duration, Instant},
};

use crate::{
    Binding, CaptureSession, Error, InputEvent, PttEvent, PttStateMachine, Trigger,
    listener::{Handle, Handler, ListenerControl},
};

/// How often the worker compares held inputs with their physical state.
const CHECK_INTERVAL: Duration = Duration::from_millis(250);

/// What a [`Source`] saw, oldest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceEvent {
    /// A key or button changed at this time. Repeated downs are harmless.
    Input(InputEvent, Instant),
    /// This input was already down when the source began to see input again.
    /// It stays silent until it is released and pressed.
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "only macOS lists held modifiers on each event")
    )]
    AlreadyDown(Trigger),
    /// Edges were lost: a full queue, a disabled tap, a changed device or a
    /// new session. Always the last event of a batch.
    #[cfg_attr(
        target_os = "windows",
        allow(dead_code, reason = "Windows does not report lost raw input")
    )]
    Reset,
}

/// An operating system's event source. It stays on the worker's thread.
pub(crate) trait Source {
    /// Check, and possibly ask for, access. Runs on the caller's thread before
    /// the worker starts.
    fn authorize() -> Result<(), Error> {
        Ok(())
    }

    /// How long [`Self::released`] may still say up after a press arrived.
    /// Until it has said down once, only this time without another down event
    /// makes an input count as released.
    const STATE_LAG: Duration = Duration::ZERO;

    /// Wait a few milliseconds for input, then return what arrived.
    fn poll(&mut self) -> Result<Vec<SourceEvent>, Error>;

    /// The inputs in `held` that are physically up, or that this source no
    /// longer knows. Say up when in doubt. The answer never opens the
    /// microphone.
    fn released(&mut self, held: &HashSet<Trigger>) -> Result<Vec<Trigger>, Error>;

    /// Whether the source may still listen. An error stops the listener.
    fn health(&self) -> Result<(), Error> {
        Ok(())
    }

    /// Whether the system withholds input for now, such as while a password
    /// field has focus on macOS. Checked on every pass, so it must be cheap.
    fn paused(&self) -> bool {
        false
    }

    /// Listen again after a pause or a [`SourceEvent::Reset`].
    fn resume(&mut self) {}

    /// The stand-in for a shortcut that the system owns. The app cannot
    /// replace it.
    fn system_binding(&self) -> Option<Binding> {
        None
    }
}

/// Lets one listener or one capture run at a time. Clones share it.
#[derive(Clone, Default)]
pub(crate) struct Slot {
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

impl Slot {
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

    /// Run a listener. `open` creates its source on the worker's thread.
    pub(crate) fn start<S: Source>(
        &self,
        handler: Handler,
        open: impl FnOnce() -> Result<S, Error> + Send + 'static,
    ) -> Result<Handle, Error> {
        let lease = self.reserve(Usage::Running)?;
        S::authorize()?;
        let worker = Worker::spawn(Session::running(handler), Arc::clone(&lease), open)?;
        Ok(Handle::new(Box::new(Control {
            worker,
            lease: Mutex::new(Some(lease)),
        })))
    }

    /// Wait for one binding gesture. `open` creates the source on the worker's
    /// thread.
    pub(crate) fn capture<S: Source>(
        &self,
        timeout: Duration,
        open: impl FnOnce() -> Result<S, Error> + Send + 'static,
    ) -> Result<Binding, Error> {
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
        S::authorize()?;
        let (result, receiver) = mpsc::sync_channel(1);
        let worker = Worker::spawn(Session::capture(result, deadline), lease, open)?;
        let result = receiver.recv().unwrap_or_else(|_| Err(worker.failure()));
        worker.stop()?;
        self.shared.cancelled.store(false, Ordering::Release);
        result
    }

    pub(crate) fn cancel_capture(&self) {
        self.shared.cancelled.store(true, Ordering::Release);
    }
}

#[derive(Default)]
struct Health {
    stop: AtomicBool,
    /// The system withholds input. The worker keeps running and discards it.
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

/// Run `body`, and report a panic in it as a listener failure.
fn catch(body: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body))
        .unwrap_or_else(|_| Err(Error::Unavailable("input handler panicked".to_owned())))
}

impl Worker {
    fn spawn<S: Source>(
        mut session: Session,
        lease: Arc<Lease>,
        open: impl FnOnce() -> Result<S, Error> + Send + 'static,
    ) -> Result<Self, Error> {
        let (commands, receiver) = mpsc::channel();
        let (ready, initialized) = mpsc::sync_channel(1);
        let health = Arc::new(Health::default());
        let worker_health = Arc::clone(&health);
        let join = thread::Builder::new()
            .name("ss-input".to_owned())
            .spawn(move || {
                let result = catch(|| {
                    let mut source = match open() {
                        Ok(source) => source,
                        Err(error) => {
                            let _ = ready.send(Err(error.clone()));
                            return Err(error);
                        }
                    };
                    if ready.send(Ok(())).is_err() {
                        return Ok(());
                    }
                    let result = catch(|| {
                        run(
                            &mut source,
                            &mut session,
                            &receiver,
                            &worker_health,
                            &lease.shared.cancelled,
                        )
                    });
                    // Release whatever ended the loop, also after a panic, and
                    // before closing the source, which can wait for the system.
                    catch(|| {
                        session.close(&result);
                        Ok(())
                    })
                    .and(result)
                });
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
                "input thread stopped during startup".to_owned(),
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

    /// Whether the worker still runs, paused or not.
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
                .map_err(|_| Error::Unavailable("input thread panicked".to_owned()))?;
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

/// What the worker does with input, and which inputs it believes are down.
struct Session {
    /// Every input whose down was seen without its up, also while the state
    /// machine ignores it until that up.
    held: HashSet<Trigger>,
    /// Held inputs that no physical check has read as down yet, with the time
    /// of their last down event.
    unconfirmed: HashMap<Trigger, Instant>,
    mode: Mode,
}

enum Mode {
    Running {
        machine: PttStateMachine,
        handler: Handler,
    },
    Capture {
        gesture: CaptureSession,
        result: SyncSender<Result<Binding, Error>>,
        deadline: Instant,
    },
}

fn edge(event: InputEvent) -> (Trigger, bool) {
    match event {
        InputEvent::Key { code, pressed } => (Trigger::Key(code), pressed),
        InputEvent::Mouse { button, pressed } => (Trigger::Mouse(button), pressed),
    }
}

fn input(trigger: Trigger, pressed: bool) -> InputEvent {
    match trigger {
        Trigger::Key(code) => InputEvent::key(code, pressed),
        Trigger::Mouse(button) => InputEvent::mouse(button, pressed),
    }
}

impl Session {
    fn running(handler: Handler) -> Self {
        Self {
            held: HashSet::new(),
            unconfirmed: HashMap::new(),
            mode: Mode::Running {
                machine: PttStateMachine::new(Vec::new()),
                handler,
            },
        }
    }

    fn capture(result: SyncSender<Result<Binding, Error>>, deadline: Instant) -> Self {
        Self {
            held: HashSet::new(),
            unconfirmed: HashMap::new(),
            mode: Mode::Capture {
                gesture: CaptureSession::new(true),
                result,
                deadline,
            },
        }
    }

    /// Apply one observed edge. Returns true when it completed a capture.
    fn input(&mut self, event: InputEvent, at: Instant) -> bool {
        let (trigger, pressed) = edge(event);
        let changed = if pressed {
            let fresh = self.held.insert(trigger);
            // A repeat shows that the input was still down.
            if fresh || self.unconfirmed.contains_key(&trigger) {
                self.unconfirmed.insert(trigger, at);
            }
            fresh
        } else {
            self.unconfirmed.remove(&trigger);
            self.held.remove(&trigger)
        };
        if !changed {
            return false;
        }
        match &mut self.mode {
            Mode::Running { machine, handler } => {
                emit(handler, machine.handle(event, at));
                false
            }
            Mode::Capture {
                gesture, result, ..
            } => gesture.push(event).is_some_and(|binding| {
                let _ = result.try_send(Ok(binding));
                true
            }),
        }
    }

    fn already_down(&mut self, trigger: Trigger) {
        match &mut self.mode {
            Mode::Running { machine, .. } => {
                if self.held.insert(trigger) {
                    machine.suppress(input(trigger, true));
                }
            }
            // A modifier held since before the gesture is part of it.
            Mode::Capture { .. } => {
                self.input(input(trigger, true), Instant::now());
            }
        }
    }

    /// The held inputs whose release was missed. Every check reads all of
    /// them. In between, a source whose state trails its events is asked about
    /// the unconfirmed ones, so that a press is confirmed as soon as it can be.
    fn lost<S: Source>(
        &mut self,
        source: &mut S,
        check_due: bool,
        now: Instant,
    ) -> Result<Vec<Trigger>, Error> {
        let asked = if check_due {
            self.held.clone()
        } else if S::STATE_LAG.is_zero() {
            HashSet::new()
        } else {
            self.unconfirmed.keys().copied().collect()
        };
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let mut up = source.released(&asked)?;
        self.unconfirmed
            .retain(|trigger, _| !asked.contains(trigger) || up.contains(trigger));
        up.retain(|trigger| {
            self.unconfirmed
                .get(trigger)
                .is_none_or(|&down| now.saturating_duration_since(down) >= S::STATE_LAG)
        });
        Ok(up)
    }

    /// A physical check found an input up whose release was never seen. Close
    /// a chord it breaks without the listener's release delay.
    fn repair(&mut self, trigger: Trigger) {
        self.held.remove(&trigger);
        self.unconfirmed.remove(&trigger);
        match &mut self.mode {
            Mode::Running { machine, handler } => {
                emit(
                    handler,
                    machine.repair_release(input(trigger, false), Instant::now()),
                );
            }
            // A physical check must never complete a gesture.
            Mode::Capture { gesture, .. } => gesture.forget(trigger),
        }
    }

    fn poll(&mut self, now: Instant) {
        if let Mode::Running { machine, handler } = &mut self.mode {
            emit(handler, machine.poll(now));
        }
    }

    /// Emit the release without a delay, or start a capture gesture over.
    fn release(&mut self) {
        match &mut self.mode {
            Mode::Running { machine, handler } => emit(handler, machine.force_release()),
            Mode::Capture { gesture, .. } => {
                *gesture = CaptureSession::new(true);
                self.held.clear();
                self.unconfirmed.clear();
            }
        }
    }

    /// Input was withheld or lost. Release, and let only a fresh press open
    /// the microphone again: an input that is still down stays ignored until
    /// its up.
    fn recover(&mut self, source: &mut impl Source) -> Result<(), Error> {
        self.release();
        source.health()?;
        for trigger in source.released(&self.held)? {
            self.repair(trigger);
        }
        source.resume();
        Ok(())
    }

    fn command(&mut self, command: Command, now: Instant) -> Result<(), Error> {
        let Mode::Running { machine, handler } = &mut self.mode else {
            return Err(Error::NotRunning);
        };
        match command {
            Command::Bindings(bindings) => emit(handler, machine.update_bindings(bindings, now)),
            Command::Delay(delay) => emit(handler, machine.set_release_delay(delay, now)),
            Command::Release => emit(handler, machine.force_release()),
        }
        Ok(())
    }

    fn close(&mut self, ended: &Result<(), Error>) {
        self.release();
        if let Mode::Capture { result, .. } = &self.mode {
            let error = ended.clone().err().unwrap_or(Error::CaptureCancelled);
            let _ = result.try_send(Err(error));
        }
    }
}

fn emit(handler: &Handler, edges: impl IntoIterator<Item = PttEvent>) {
    for edge in edges {
        handler(edge);
    }
}

fn run(
    source: &mut impl Source,
    session: &mut Session,
    commands: &Receiver<Request>,
    health: &Health,
    cancelled: &AtomicBool,
) -> Result<(), Error> {
    let system_binding = source.system_binding();
    if let Some(binding) = system_binding
        && matches!(session.mode, Mode::Running { .. })
    {
        session.command(Command::Bindings(vec![binding]), Instant::now())?;
    }
    let mut last_check = Instant::now();
    while !health.stop.load(Ordering::Acquire) {
        while let Ok(request) = commands.try_recv() {
            let result =
                if system_binding.is_some() && matches!(request.command, Command::Bindings(_)) {
                    Err(Error::Unavailable(
                        "Configure the system-owned shortcut through the portal".to_owned(),
                    ))
                } else {
                    session.command(request.command, Instant::now())
                };
            let _ = request.response.send(result);
        }
        let now = Instant::now();
        if let Mode::Capture { deadline, .. } = session.mode {
            if cancelled.load(Ordering::Acquire) {
                return Err(Error::CaptureCancelled);
            }
            if now >= deadline {
                return Err(Error::CaptureTimeout);
            }
        }
        let check_due = now.duration_since(last_check) >= CHECK_INTERVAL;
        if check_due {
            source.health()?;
            last_check = now;
        }
        if source.paused() {
            if matches!(session.mode, Mode::Capture { .. }) {
                return Err(Error::SecureInput);
            }
            // Set before the release edge, so its receiver can see why.
            if !health.paused.swap(true, Ordering::AcqRel) {
                session.release();
                tracing::debug!("the input listener paused");
            }
            // Input during the pause is discarded unseen.
            source.poll()?;
            continue;
        }
        if health.paused.load(Ordering::Acquire) {
            session.recover(source)?;
            health.paused.store(false, Ordering::Release);
            tracing::debug!("the input listener resumed");
        }
        session.poll(now);
        // Sleep, a focus change, another program or an unplugged device can
        // lose an up. Read the physical state before taking queued edges: an
        // observed release then keeps its normal delay, and an observed press
        // proves the input is down.
        let mut lost = session.lost(source, check_due, now)?;
        let events = source.poll()?;
        lost.retain(|&trigger| {
            !events
                .iter()
                .any(|event| matches!(event, SourceEvent::Input(e, _) if edge(*e).0 == trigger))
        });
        // Repair first, so a fresh press cannot complete a chord with a
        // modifier that is already up.
        for trigger in lost {
            session.repair(trigger);
        }
        for event in events {
            if health.stop.load(Ordering::Acquire) {
                return Ok(());
            }
            match event {
                SourceEvent::Input(event, at) => {
                    if session.input(event, at) {
                        return Ok(());
                    }
                }
                SourceEvent::AlreadyDown(trigger) => session.already_down(trigger),
                SourceEvent::Reset => session.recover(source)?,
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
