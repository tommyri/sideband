//! Runs the real worker loop on the test's own thread, so a scripted source
//! decides exactly what happens between two passes.

use std::{collections::VecDeque, rc::Rc};

use super::*;

/// Longer than the interval between physical-state checks.
pub(crate) const CHECK: Duration = Duration::from_millis(260);

/// One pass of the loop: change what the source reports next.
pub(crate) type Step<T> = Box<dyn FnOnce(&mut T)>;

/// Steps for a scripted source. The loop stops when they run out.
pub(crate) struct Script<T> {
    steps: VecDeque<Step<T>>,
    health: Arc<Health>,
}

impl<T> Script<T> {
    /// Call this from the source's `poll`.
    pub(crate) fn advance(&mut self, state: &mut T) {
        match self.steps.pop_front() {
            Some(step) => step(state),
            None => self.health.stop.store(true, Ordering::Release),
        }
    }
}

/// Edges the handler received since the last call.
#[derive(Clone)]
pub(crate) struct Edges(Rc<Receiver<PttEvent>>);

impl Edges {
    pub(crate) fn take(&self) -> Vec<PttEvent> {
        self.0.try_iter().collect()
    }
}

/// A session that plays scripts through the real loop.
pub(crate) struct Player(Session);

impl Player {
    pub(crate) fn listening(bindings: &[Binding], release_delay: Duration) -> (Self, Edges) {
        let (sent, received) = mpsc::channel();
        let mut session = Session::running(Box::new(move |edge| {
            let _ = sent.send(edge);
        }));
        let now = Instant::now();
        session
            .command(Command::Delay(release_delay), now)
            .and_then(|()| session.command(Command::Bindings(bindings.to_vec()), now))
            .unwrap();
        (Self(session), Edges(Rc::new(received)))
    }

    pub(crate) fn capturing(timeout: Duration) -> (Self, Receiver<Result<Binding, Error>>) {
        let (result, captured) = mpsc::sync_channel(1);
        let session = Session::capture(result, Instant::now() + timeout);
        (Self(session), captured)
    }

    /// Run the loop over `steps`, without closing the session at the end.
    pub(crate) fn play<T, S: Source>(
        &mut self,
        steps: Vec<Step<T>>,
        source: impl FnOnce(Script<T>) -> S,
    ) -> Result<(), Error> {
        let (_commands, requests) = mpsc::channel();
        let health = Arc::new(Health::default());
        let mut source = source(Script {
            steps: steps.into(),
            health: Arc::clone(&health),
        });
        run(
            &mut source,
            &mut self.0,
            &requests,
            &health,
            &AtomicBool::new(false),
        )
    }

    /// End the session as the worker does after its loop.
    pub(crate) fn close(&mut self, ended: &Result<(), Error>) {
        self.0.close(ended);
    }

    /// Close the microphone at once, as [`crate::Handle::force_release`] does.
    pub(crate) fn force_release(&mut self) {
        self.0.command(Command::Release, Instant::now()).unwrap();
    }
}
