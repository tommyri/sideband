use super::{
    testing::{CHECK, Edges, Player, Script, Step},
    *,
};
use crate::{Code, ModifierSet, MouseButton, PttEvent::*};

const V: Trigger = Trigger::Key(Code::KeyV);
const CTRL: Trigger = Trigger::Key(Code::ControlLeft);
/// A release delay no test waits for. Only an immediate release gets past it.
const LONG: Duration = Duration::from_secs(60);

/// A simulated operating system.
#[derive(Default)]
struct System {
    /// What the hardware really does, seen or not.
    down: HashSet<Trigger>,
    events: Vec<SourceEvent>,
    paused: bool,
    failure: Option<Error>,
    denied: Option<Error>,
    panic: bool,
    resumed: usize,
    owned: Option<Binding>,
}

impl System {
    fn press(&mut self, trigger: Trigger) {
        self.down.insert(trigger);
        self.repeat(trigger);
    }
    /// A down without a new physical press, as Windows sends while held.
    fn repeat(&mut self, trigger: Trigger) {
        self.events
            .push(SourceEvent::Input(input(trigger, true), Instant::now()));
    }
    fn release(&mut self, trigger: Trigger) {
        self.lose_release(trigger);
        self.events
            .push(SourceEvent::Input(input(trigger, false), Instant::now()));
    }
    /// The hardware releases, but no event ever says so.
    fn lose_release(&mut self, trigger: Trigger) {
        self.down.remove(&trigger);
    }
    /// The queue overflowed. The source drops what it held, as all do.
    fn overflow(&mut self) {
        self.events = vec![SourceEvent::Reset];
    }
    fn take(&mut self) -> Result<Vec<SourceEvent>, Error> {
        assert!(!std::mem::take(&mut self.panic), "simulated panic");
        self.failure.take().map_or(Ok(()), Err)?;
        Ok(std::mem::take(&mut self.events))
    }
    fn released(&self, held: &HashSet<Trigger>) -> Vec<Trigger> {
        held.difference(&self.down).copied().collect()
    }
}

/// With `TRAILS`, the physical state may trail the events, as on Windows.
struct Scripted<const TRAILS: bool> {
    script: Script<System>,
    system: System,
}

/// How long the state of a [`Scripted`] source may trail.
const LAG: Duration = Duration::from_millis(800);

impl<const TRAILS: bool> Source for Scripted<TRAILS> {
    const STATE_LAG: Duration = if TRAILS { LAG } else { Duration::ZERO };

    fn poll(&mut self) -> Result<Vec<SourceEvent>, Error> {
        self.script.advance(&mut self.system);
        self.system.take()
    }
    fn released(&mut self, held: &HashSet<Trigger>) -> Result<Vec<Trigger>, Error> {
        Ok(self.system.released(held))
    }
    fn health(&self) -> Result<(), Error> {
        self.system.denied.clone().map_or(Ok(()), Err)
    }
    fn paused(&self) -> bool {
        self.system.paused
    }
    fn resume(&mut self) {
        self.system.resumed += 1;
    }
}

fn play(player: &mut Player, steps: Vec<Step<System>>) -> Result<(), Error> {
    player.play(steps, |script| Scripted::<false> {
        script,
        system: System::default(),
    })
}

fn play_trailing(player: &mut Player, steps: Vec<Step<System>>) -> Result<(), Error> {
    player.play(steps, |script| Scripted::<true> {
        script,
        system: System::default(),
    })
}

fn step(change: impl FnOnce(&mut System) + 'static) -> Step<System> {
    Box::new(change)
}

/// Let the next pass be due for a physical-state check.
fn wait() -> Step<System> {
    step(|_| thread::sleep(CHECK))
}

fn expect(edges: &Edges, wanted: &'static [PttEvent]) -> Step<System> {
    let edges = edges.clone();
    step(move |_| assert_eq!(edges.take(), wanted))
}

fn ptt(release_delay: Duration) -> (Player, Edges) {
    Player::listening(&[Binding::key(Code::KeyV)], release_delay)
}

#[test]
fn a_press_opens_at_once_and_a_release_waits_for_the_delay() {
    const DELAY: Duration = Duration::from_millis(500);
    for trigger in [V, Trigger::Mouse(MouseButton::Mouse4)] {
        let binding = match trigger {
            Trigger::Key(code) => Binding::key(code),
            Trigger::Mouse(button) => Binding::mouse(button),
        };
        let (mut player, edges) = Player::listening(&[binding], DELAY);
        play(
            &mut player,
            vec![
                step(move |system| system.press(trigger)),
                expect(&edges, &[Pressed]),
                step(move |system| system.release(trigger)),
                expect(&edges, &[]),
                step(|_| thread::sleep(DELAY)),
                step(|_| {}),
                expect(&edges, &[Released]),
            ],
        )
        .unwrap();
        player.close(&Ok(()));
        assert_eq!(edges.take(), []);
    }
}

#[test]
fn a_missed_release_closes_once_without_the_delay_and_takes_a_fresh_press() {
    let (mut player, edges) = ptt(LONG);
    play(
        &mut player,
        vec![
            step(|system| system.press(V)),
            wait(),
            step(|_| {}),
            // Held, and confirmed as held by a check.
            expect(&edges, &[Pressed]),
            step(|system| {
                system.lose_release(V);
                thread::sleep(CHECK);
            }),
            step(|_| {}),
            expect(&edges, &[Released]),
            wait(),
            step(|_| {}),
            expect(&edges, &[]),
            step(|system| system.press(V)),
            expect(&edges, &[Pressed]),
        ],
    )
    .unwrap();
}

#[test]
fn a_check_right_after_a_press_cannot_end_it_before_the_state_catches_up() {
    // A button never repeats, so an early release would last the whole hold.
    for trigger in [V, Trigger::Mouse(MouseButton::Mouse4)] {
        let (mut player, edges) = Player::listening(
            &[
                Binding::key(Code::KeyV),
                Binding::mouse(MouseButton::Mouse4),
            ],
            LONG,
        );
        play_trailing(
            &mut player,
            vec![
                step(move |system| {
                    // The next pass is due for a check, and still reads up.
                    thread::sleep(CHECK);
                    system.repeat(trigger);
                }),
                step(|_| {}),
                step(|_| {}),
                expect(&edges, &[Pressed]),
                step(move |system| {
                    system.down.insert(trigger);
                }),
                wait(),
                step(|_| {}),
                expect(&edges, &[]),
                // Once the state caught up, a missed release waits only for
                // the next check.
                step(move |system| {
                    system.lose_release(trigger);
                    thread::sleep(CHECK);
                }),
                step(|_| {}),
                expect(&edges, &[Released]),
            ],
        )
        .unwrap();
    }
}

#[test]
fn a_short_press_is_confirmed_between_checks_so_its_missed_release_is_not_delayed() {
    let (mut player, edges) = ptt(LONG);
    play_trailing(
        &mut player,
        vec![
            step(|system| system.press(V)),
            step(|_| {}),
            step(|system| {
                system.lose_release(V);
                thread::sleep(CHECK);
            }),
            step(|_| {}),
            expect(&edges, &[Pressed, Released]),
        ],
    )
    .unwrap();
}

#[test]
fn a_swallowed_key_stays_open_while_it_repeats_and_closes_once_after() {
    // Another program hides the key from the system, so it always reads up.
    let (mut player, edges) = ptt(LONG);
    let mut steps = vec![step(|system| system.repeat(V))];
    for _ in 0..4 {
        steps.push(step(|system| {
            thread::sleep(CHECK);
            system.repeat(V);
        }));
    }
    steps.extend([
        step(|_| {}),
        expect(&edges, &[Pressed]),
        // The repeats end without a release: closed, but not before the lag.
        wait(),
        step(|_| {}),
        expect(&edges, &[]),
        step(|_| thread::sleep(LAG)),
        step(|_| {}),
        expect(&edges, &[Released]),
        wait(),
        step(|_| {}),
        expect(&edges, &[]),
        // An observed release keeps its delay.
        step(|system| system.repeat(V)),
        step(|system| system.release(V)),
        step(|_| {}),
        expect(&edges, &[Pressed]),
    ]);
    play_trailing(&mut player, steps).unwrap();
}

#[test]
fn a_button_that_never_reads_down_closes_once_after_the_lag() {
    // It never repeats either, so nothing tells it from a missed release.
    let button = Trigger::Mouse(MouseButton::Mouse5);
    let (mut player, edges) = Player::listening(&[Binding::mouse(MouseButton::Mouse5)], LONG);
    play_trailing(
        &mut player,
        vec![
            step(move |system| system.repeat(button)),
            step(|_| thread::sleep(LAG / 2)),
            step(|_| {}),
            expect(&edges, &[Pressed]),
            // Not a check interval later: the lag alone decides.
            step(|_| thread::sleep(LAG / 2)),
            step(|_| {}),
            expect(&edges, &[Released]),
            wait(),
            step(|_| {}),
            expect(&edges, &[]),
        ],
    )
    .unwrap();
}

#[test]
fn an_observed_release_keeps_its_delay_when_a_check_is_due() {
    let (mut player, edges) = ptt(LONG);
    play(
        &mut player,
        vec![
            step(|system| system.press(V)),
            step(|system| {
                // The hardware is up before the check reads it.
                system.lose_release(V);
                thread::sleep(CHECK);
            }),
            // The matching edge arrives in the same pass.
            step(|system| system.release(V)),
            expect(&edges, &[Pressed]),
            wait(),
            step(|_| {}),
            expect(&edges, &[]),
        ],
    )
    .unwrap();
    player.close(&Ok(()));
    assert_eq!(edges.take(), [Released]);
}

#[test]
fn a_modifier_with_a_missed_release_cannot_complete_a_fresh_chord() {
    let chord = Binding::key(Code::KeyV).with_modifiers(ModifierSet::CTRL);
    let (mut player, edges) = Player::listening(&[chord], LONG);
    play(
        &mut player,
        vec![
            step(|system| system.press(CTRL)),
            step(|system| {
                system.lose_release(CTRL);
                thread::sleep(CHECK);
            }),
            step(|system| system.press(V)),
            expect(&edges, &[]),
        ],
    )
    .unwrap();
}

#[test]
fn a_repeated_press_cannot_reopen_after_a_forced_release() {
    let (mut player, edges) = ptt(LONG);
    play(&mut player, vec![step(|system| system.press(V))]).unwrap();
    player.force_release();
    assert_eq!(edges.take(), [Pressed, Released]);
    play(
        &mut player,
        vec![
            step(|system| system.press(V)),
            expect(&edges, &[]),
            step(|system| system.release(V)),
            step(|system| system.press(V)),
            expect(&edges, &[Pressed]),
        ],
    )
    .unwrap();
}

#[test]
fn queue_overflow_releases_and_a_held_key_needs_a_fresh_press() {
    let (mut player, edges) = ptt(LONG);
    play(
        &mut player,
        vec![
            step(|system| system.press(V)),
            step(System::overflow),
            // Still held: neither a repeat nor a check opens it again.
            step(|system| system.repeat(V)),
            wait(),
            step(|system| system.repeat(V)),
            expect(&edges, &[Pressed, Released]),
            step(|system| {
                assert_eq!(system.resumed, 1);
                system.release(V);
            }),
            step(|system| system.press(V)),
            expect(&edges, &[Pressed]),
            // This time the lost edges include the release.
            step(|system| {
                system.lose_release(V);
                system.overflow();
            }),
            step(|system| system.press(V)),
            expect(&edges, &[Released, Pressed]),
        ],
    )
    .unwrap();
}

#[test]
fn a_pause_releases_at_once_stays_silent_and_needs_a_fresh_press() {
    let (mut player, edges) = ptt(LONG);
    play(
        &mut player,
        vec![
            step(|system| system.press(V)),
            step(|system| system.paused = true),
            expect(&edges, &[Pressed, Released]),
            // Typing a password reaches nobody.
            step(|system| {
                system.press(V);
                system.overflow();
            }),
            step(|system| system.press(CTRL)),
            wait(),
            step(|system| system.paused = false),
            step(|system| system.repeat(V)),
            expect(&edges, &[]),
            step(|system| {
                assert_eq!(system.resumed, 1);
                system.release(V);
            }),
            step(|system| system.press(V)),
            expect(&edges, &[Pressed]),
            // The release happens while input is withheld.
            step(|system| system.paused = true),
            step(|system| system.release(V)),
            step(|system| system.paused = false),
            step(|system| system.press(V)),
            expect(&edges, &[Released, Pressed]),
        ],
    )
    .unwrap();
}

#[test]
fn an_input_that_was_already_down_stays_silent_until_it_is_pressed_again() {
    let (mut player, edges) = ptt(LONG);
    play(
        &mut player,
        vec![
            step(|system| {
                system.down.insert(V);
                system.events.push(SourceEvent::AlreadyDown(V));
            }),
            step(|system| system.repeat(V)),
            expect(&edges, &[]),
            step(|system| system.release(V)),
            step(|system| system.press(V)),
            expect(&edges, &[Pressed]),
        ],
    )
    .unwrap();
}

#[test]
fn losing_access_stops_the_loop_also_during_a_pause() {
    for paused in [false, true] {
        let (mut player, edges) = ptt(LONG);
        let ended = play(
            &mut player,
            vec![
                step(|system| system.press(V)),
                step(move |system| {
                    system.paused = paused;
                    system.denied = Some(Error::Unavailable("denied".to_owned()));
                    thread::sleep(CHECK);
                }),
                step(|_| panic!("the loop must end")),
            ],
        );
        assert_eq!(ended, Err(Error::Unavailable("denied".to_owned())));
        player.close(&ended);
        assert_eq!(edges.take(), [Pressed, Released]);
    }
}

#[test]
fn a_missed_modifier_release_neither_completes_nor_blocks_a_capture() {
    let (mut player, captured) = Player::capturing(LONG);
    play(
        &mut player,
        vec![
            step(|system| system.press(CTRL)),
            step(|system| {
                system.lose_release(CTRL);
                thread::sleep(CHECK);
            }),
            step(|_| {}),
            step(|system| system.press(V)),
            step(|_| panic!("the capture must end")),
        ],
    )
    .unwrap();
    assert_eq!(captured.recv().unwrap(), Ok(Binding::key(Code::KeyV)));
}

#[test]
fn a_capture_starts_over_after_lost_input_and_keeps_held_modifiers() {
    let (mut player, captured) = Player::capturing(LONG);
    play(
        &mut player,
        vec![
            step(|system| {
                system.press(CTRL);
                system.press(Trigger::Key(Code::ShiftLeft));
            }),
            step(|system| {
                system.lose_release(Trigger::Key(Code::ShiftLeft));
                system.overflow();
            }),
            step(|system| {
                system.events.push(SourceEvent::AlreadyDown(CTRL));
                system.press(V);
            }),
        ],
    )
    .unwrap();
    assert_eq!(
        captured.recv().unwrap(),
        Ok(Binding::key(Code::KeyV).with_modifiers(ModifierSet::CTRL))
    );
}

#[test]
fn a_capture_ends_without_a_shortcut_when_input_pauses_or_time_runs_out() {
    let (mut player, captured) = Player::capturing(LONG);
    let ended = play(
        &mut player,
        vec![
            step(|system| system.press(CTRL)),
            step(|system| system.paused = true),
            step(|_| panic!("the capture must end")),
        ],
    );
    player.close(&ended);
    assert_eq!(captured.recv().unwrap(), Err(Error::SecureInput));

    let (mut player, captured) = Player::capturing(Duration::ZERO);
    let ended = play(&mut player, vec![]);
    player.close(&ended);
    assert_eq!(captured.recv().unwrap(), Err(Error::CaptureTimeout));
}

/// The same system behind a real worker thread.
#[derive(Clone, Default)]
struct Remote(Arc<Mutex<System>>);

impl Remote {
    fn change(&self, change: impl FnOnce(&mut System)) {
        change(&mut self.0.lock().unwrap());
    }
    fn open(&self) -> impl FnOnce() -> Result<Self, Error> + Send + 'static {
        let remote = self.clone();
        move || Ok(remote)
    }
    /// Start a listener bound to V, with a release delay nobody waits for.
    fn listen(&self, slot: &Slot) -> (Handle, Receiver<PttEvent>) {
        let (sent, received) = mpsc::channel();
        let handle = slot
            .start(
                Box::new(move |edge| {
                    let _ = sent.send(edge);
                }),
                self.open(),
            )
            .unwrap();
        handle.set_release_delay(LONG).unwrap();
        handle.update_bindings(&[Binding::key(Code::KeyV)]).unwrap();
        (handle, received)
    }
}

impl Source for Remote {
    fn poll(&mut self) -> Result<Vec<SourceEvent>, Error> {
        thread::sleep(Duration::from_millis(1));
        let mut system = self.0.lock().unwrap_or_else(|poisoned| {
            self.0.clear_poison();
            poisoned.into_inner()
        });
        system.take()
    }
    fn released(&mut self, held: &HashSet<Trigger>) -> Result<Vec<Trigger>, Error> {
        Ok(self.0.lock()?.released(held))
    }
    fn paused(&self) -> bool {
        self.0.lock().unwrap().paused
    }
    fn system_binding(&self) -> Option<Binding> {
        self.0.lock().unwrap().owned
    }
}

#[track_caller]
fn next(edges: &Receiver<PttEvent>) -> PttEvent {
    edges.recv_timeout(Duration::from_secs(5)).unwrap()
}

#[track_caller]
fn wait_until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn one_session_runs_at_a_time_and_stopping_releases() {
    let (slot, system) = (Slot::default(), Remote::default());
    let (handle, edges) = system.listen(&slot);
    assert_eq!(handle.status(), Ok(()));
    let never = || -> Result<Remote, Error> { panic!("a busy slot opens no source") };
    assert!(matches!(
        slot.clone().start(Box::new(|_| {}), never),
        Err(Error::AlreadyRunning)
    ));
    assert_eq!(slot.capture(LONG, never), Err(Error::AlreadyRunning));
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
    handle.stop().unwrap();
    assert_eq!(edges.iter().collect::<Vec<_>>(), [Released]);

    // A capture gets its turn, and so does the next listener.
    let capture = {
        let (slot, open) = (slot.clone(), system.open());
        thread::spawn(move || slot.capture(LONG, open))
    };
    wait_until(|| slot.shared.usage.lock().unwrap().is_some());
    assert!(matches!(
        slot.start(Box::new(|_| {}), never),
        Err(Error::CaptureInProgress)
    ));
    system.change(|system| system.press(V));
    assert_eq!(capture.join().unwrap(), Ok(Binding::key(Code::KeyV)));
    let (_handle, edges) = system.listen(&slot);
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
}

#[test]
fn a_capture_can_be_cancelled_before_and_while_it_waits() {
    let (slot, system) = (Slot::default(), Remote::default());
    let never = || -> Result<Remote, Error> { panic!("nothing to open") };
    slot.cancel_capture();
    assert_eq!(slot.capture(LONG, never), Err(Error::CaptureCancelled));
    assert_eq!(
        slot.capture(Duration::ZERO, never),
        Err(Error::CaptureTimeout)
    );
    let capture = {
        let (slot, open) = (slot.clone(), system.open());
        thread::spawn(move || slot.capture(LONG, open))
    };
    wait_until(|| slot.shared.usage.lock().unwrap().is_some());
    thread::sleep(Duration::from_millis(20));
    slot.cancel_capture();
    assert_eq!(capture.join().unwrap(), Err(Error::CaptureCancelled));
}

#[test]
fn a_failed_listener_releases_reports_why_and_can_be_restarted() {
    let (slot, system) = (Slot::default(), Remote::default());
    let lost = Error::Unavailable("device lost".to_owned());

    let refused = lost.clone();
    let open = move || -> Result<Remote, Error> { Err(refused) };
    assert_eq!(slot.start(Box::new(|_| {}), open).err(), Some(lost.clone()));

    let (handle, edges) = system.listen(&slot);
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
    let failure = lost.clone();
    system.change(move |system| system.failure = Some(failure));
    assert_eq!(next(&edges), Released);
    wait_until(|| handle.status().is_err());
    assert_eq!(handle.status(), Err(lost.clone()));
    assert_eq!(handle.update_bindings(&[]), Err(lost));
    drop(handle);

    let (handle, edges) = system.listen(&slot);
    assert_eq!(handle.status(), Ok(()));
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
}

#[test]
fn a_panic_on_the_worker_still_releases() {
    let (slot, system) = (Slot::default(), Remote::default());
    let (handle, edges) = system.listen(&slot);
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
    system.change(|system| system.panic = true);
    assert_eq!(next(&edges), Released);
    wait_until(|| handle.status().is_err());
    assert!(matches!(handle.status(), Err(Error::Unavailable(_))));
}

#[test]
fn a_paused_listener_reports_it_takes_commands_and_resumes() {
    let (slot, system) = (Slot::default(), Remote::default());
    system.change(|system| system.paused = true);
    let (handle, edges) = system.listen(&slot);
    wait_until(|| handle.status() == Err(Error::SecureInput));
    handle.update_bindings(&[Binding::key(Code::KeyV)]).unwrap();
    system.change(|system| system.paused = false);
    wait_until(|| handle.status() == Ok(()));
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
    // Sideband stops the listener for its own password fields.
    system.change(|system| system.paused = true);
    assert_eq!(next(&edges), Released);
    handle.stop().unwrap();
    assert_eq!(edges.iter().count(), 0);
}

#[test]
fn the_app_cannot_replace_a_binding_that_the_system_owns() {
    let (slot, system) = (Slot::default(), Remote::default());
    system.change(|system| system.owned = Some(Binding::key(Code::KeyV)));
    let (sent, edges) = mpsc::channel();
    let handle = slot
        .start(
            Box::new(move |edge| sent.send(edge).unwrap()),
            system.open(),
        )
        .unwrap();
    assert!(matches!(
        handle.update_bindings(&[]),
        Err(Error::Unavailable(_))
    ));
    system.change(|system| system.press(V));
    assert_eq!(next(&edges), Pressed);
}

#[test]
fn a_handler_cannot_wait_for_its_own_worker_but_may_drop_the_handle() {
    let (slot, system) = (Slot::default(), Remote::default());
    let own = Arc::new(Mutex::new(None::<Handle>));
    let (sent, results) = mpsc::channel();
    let handler_own = Arc::clone(&own);
    let handle = slot
        .start(
            Box::new(move |_| {
                if let Some(handle) = handler_own.lock().unwrap().take() {
                    sent.send(handle.force_release()).unwrap();
                }
            }),
            system.open(),
        )
        .unwrap();
    handle.update_bindings(&[Binding::key(Code::KeyV)]).unwrap();
    *own.lock().unwrap() = Some(handle);
    system.change(|system| system.press(V));
    assert_eq!(
        results.recv_timeout(Duration::from_secs(5)).unwrap(),
        Err(Error::ReentrantControl)
    );
    // The dropped handle stops the worker and frees the slot.
    wait_until(|| slot.shared.usage.lock().unwrap().is_none());
}
