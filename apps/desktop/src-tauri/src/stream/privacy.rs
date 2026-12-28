//! The capture worker owns transitions. No native capture session survives a pause.
use super::{
    ApiError, Id, Publisher, ScreenShareError, ShareView, Sharing, error, identity::Identity, lock,
    quality, renditions, sound,
};
use ss_client_core::media::ScreenShareSession;
use ss_video::{PublisherConfig, SourceKind};
use std::time::Duration;
use tauri::{Manager, State};
use tokio::sync::{mpsc, oneshot, watch};

type Reply = oneshot::Sender<Result<(), String>>;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum PauseOrigin {
    Minimized,
    Interrupted,
    User,
}

/// A recoverable interruption keeps the track paused. None ends publication.
fn pause_reason(
    kind: SourceKind,
    unavailable: Option<&'static str>,
    error: Option<&ss_video::Error>,
) -> Option<&'static str> {
    match (kind, unavailable, error) {
        // Capture can end before the OS reports a minimize. Keep checking
        // the original window while paused. A portal has no window identity.
        (SourceKind::Window, Some("closed"), _)
        | (SourceKind::Portal, None, Some(ss_video::Error::SourceEnded)) => None,
        (_, reason, _) => Some(reason.unwrap_or("failed")),
    }
}

pub(super) enum Command {
    Pause(Reply),
    Resume(Option<Box<Selection>>, Reply, watch::Receiver<bool>),
}

#[derive(Clone)]
pub(super) struct Selection {
    pub config: PublisherConfig,
    pub quality: quality::Advice,
    identity: Identity,
    audio: sound::Scope,
}

impl Selection {
    pub fn from_picker(
        sharing: &Sharing,
        id: &str,
        preset: ss_video::Preset,
        cursor: bool,
        sound: bool,
    ) -> Result<Self, ApiError> {
        let choice = lock(&sharing.sources)
            .choices
            .get(id)
            .cloned()
            .ok_or_else(|| error("Refresh the source list."))?;
        if !choice.quality.available.contains(&quality::name(preset)) {
            return Err(error("That quality is unavailable."));
        }
        let (identity, source) = (choice.identity.clone(), choice.source.clone());
        Ok(Self {
            config: PublisherConfig {
                same_source: Some(ss_video::SameSource::new(move || {
                    identity.unavailable(&source).is_none()
                })),
                source: choice.source,
                preset,
                cursor,
                hardware_only: false,
                low: ss_video::LowRendition::Auto,
            },
            quality: choice.quality,
            identity: choice.identity,
            audio: if sound {
                choice.audio
            } else {
                sound::Scope::VideoOnly
            },
        })
    }
    fn unavailable(&self) -> Option<&'static str> {
        self.identity.unavailable(&self.config.source)
    }
    async fn loss(&self) -> &'static str {
        loop {
            if let Some(reason) = self.unavailable() {
                return reason;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }
    fn live(&self, status: &mut ShareView, session: &ScreenShareSession) {
        let source = &self.config.source;
        // Each successful transition invalidates delayed buttons and shortcuts.
        status.id = Id::generate().to_string();
        status.state = "sharing".into();
        status.kind = Some(source.kind);
        status.display = source.kind == SourceKind::Display;
        status.source = source.app.clone().unwrap_or_else(|| source.label.clone());
        status.preset = quality::name(self.config.preset);
        status.resume_preset = None;
        status.quality = self.quality.clone();
        status.cursor = self.config.cursor;
        status.reason = None;
        status.pause_origin = None;
        status.resume_sound = false;
        status.sound = sound::Live::attach(session);
        status.consent = self.audio.clone();
        status.encoder = session.stats();
        status.renditions = renditions(&status.encoder, session.low_viewers());
    }
}

#[derive(serde::Deserialize)]
pub struct Replacement {
    source: String,
    preset: String,
    cursor: bool,
    sound: bool,
}

/// Only the pending replacement from this exact paused picker may be cancelled.
#[tauri::command]
pub async fn cancel_share_change(state: State<'_, Sharing>, id: String) -> Result<(), ApiError> {
    let active = lock(&state.active);
    if let Some(active) = active.as_ref() {
        let status = lock(&active.status);
        if status.id == id
            && status.state == "paused"
            && let Some(cancel) = &status.transition
        {
            cancel.send_replace(true);
            return Ok(());
        }
    }
    Err(error("The share changed."))
}

#[tauri::command]
pub async fn share_privacy(
    state: State<'_, Sharing>,
    id: String,
    paused: bool,
    replacement: Option<Replacement>,
) -> Result<ShareView, ApiError> {
    let (done, reply) = oneshot::channel();
    let (cancel, cancelled) = watch::channel(false);
    let request = if paused {
        Command::Pause(done)
    } else {
        let next = replacement
            .map(|r| {
                Selection::from_picker(
                    &state,
                    &r.source,
                    quality::parse(&r.preset)?,
                    r.cursor,
                    r.sound,
                )
            })
            .transpose()?;
        Command::Resume(next.map(Box::new), done, cancelled)
    };
    let status = {
        let active = lock(&state.active);
        let active = active
            .as_ref()
            .ok_or_else(|| error("The share has ended."))?;
        let mut status = lock(&active.status);
        if status.transition.is_some()
            || status.id != id
            || status.state != if paused { "sharing" } else { "paused" }
        {
            return Err(error("The share changed."));
        }
        active
            .privacy
            .try_send(request)
            .map_err(|_| error("The share is busy."))?;
        status.transition = Some(cancel);
        active.status.clone()
    };
    let result = reply.await;
    let mut status = lock(&status);
    status.transition = None;
    result.map_err(error)?.map_err(error)?;
    Ok(status.clone())
}

impl ShareView {
    pub(super) fn paused(&mut self, reason: Option<&'static str>) {
        self.id = Id::generate().to_string();
        self.state = "paused".into();
        self.reason = reason;
        // Keep the cause even when restoring the window clears the notice.
        self.pause_origin = Some(match reason {
            // A Pause command can arrive while the relay acknowledges an
            // automatic pause. The user's request takes precedence.
            _ if self.transition.is_some() => PauseOrigin::User,
            None => PauseOrigin::User,
            Some("minimized") if self.kind == Some(SourceKind::Window) => PauseOrigin::Minimized,
            Some(_) => PauseOrigin::Interrupted,
        });
    }

    /// Opening Change source turns even an automatic pause into a deliberate one.
    pub(super) fn begin_switch(&mut self, server: &str, id: &str) -> Result<(), ApiError> {
        if self.server != server
            || self.id != id
            || self.state != "paused"
            || self.transition.is_some()
        {
            return Err(error("The share changed."));
        }
        self.pause_origin = Some(PauseOrigin::User);
        Ok(())
    }

    fn should_end_on_loss(&self, reason: Option<&str>) -> bool {
        matches!(
            self.pause_origin,
            Some(PauseOrigin::Minimized | PauseOrigin::Interrupted)
        ) && self.kind == Some(SourceKind::Window)
            && reason == Some("closed")
    }

    /// Only a minimize that interrupted a live window can restart capture.
    /// Reserve the transition under the same lock used by Change source.
    fn observe_source(&mut self, reason: Option<&'static str>) -> Option<watch::Receiver<bool>> {
        if self.state != "paused" || self.reason == Some("closed") {
            return None;
        }
        if self.pause_origin == Some(PauseOrigin::Minimized) {
            if reason.is_none() && self.transition.is_none() {
                // Keep Resume disabled until the first picture is published.
                let (cancel, cancelled) = watch::channel(false);
                self.transition = Some(cancel);
                return Some(cancelled);
            }
            // Regranting access or recovering from an error requires Resume.
            if reason.is_some() && reason != Some("minimized") {
                self.pause_origin = Some(PauseOrigin::Interrupted);
            }
        }
        self.reason = reason.or(self.reason.filter(|r| *r == "failed"));
        None
    }

    fn restore_failed(&mut self, unavailable: Option<&'static str>) {
        self.transition = None;
        self.reason = unavailable.or(Some("failed"));
        // Minimizing again while the first picture is loading is still
        // recoverable. Never loop on an encoder or permission failure.
        if unavailable != Some("minimized") {
            self.pause_origin = Some(PauseOrigin::Interrupted);
        }
    }
}

impl Publisher {
    pub(super) async fn publish(
        &self,
        started: &mut Option<Reply>,
        mut changes: mpsc::Receiver<quality::Change>,
        mut actions: mpsc::Receiver<Command>,
    ) -> Result<(), String> {
        let mut selection = self.initial.clone();
        let mut session = self.open(&selection, None).await?;
        let track = session.track();
        self.app
            .state::<crate::state::AppState>()
            .diagnostics
            .record("Screen sharing started");
        let mut ready = started.take();
        loop {
            {
                let mut status = lock(&self.status);
                if status.state == "stopping" {
                    return Ok(());
                }
                if ready.is_none() {
                    // Automatic restoration has no IPC caller to release the transition.
                    status.transition = None;
                }
                selection.live(&mut status, &session);
            }
            if let Some(reply) = ready.take() {
                let _ = reply.send(Ok(()));
            }
            let kind = selection.config.source.kind;
            let mut capture_ended = false;
            let (reason, ack) = tokio::select! {
                biased;
                cmd = actions.recv() => match cmd {
                    Some(Command::Pause(done)) => (None, Some(done)),
                    Some(Command::Resume(_, done, _)) => {
                        let _ = done.send(Err("Already sharing.".into()));
                        continue;
                    }
                    None => return Ok(()),
                },
                reason = selection.loss() => (pause_reason(kind, Some(reason), None), None),
                result = self.frames(&mut session, &mut changes) => match result {
                    Err(ScreenShareError::Video(e)) => {
                        capture_ended = matches!(e, ss_video::Error::SourceEnded);
                        (pause_reason(kind, selection.unavailable(), Some(&e)), None)
                    },
                    Err(other) => return Err(other.to_string()),
                    Ok(()) => return Ok(()),
                },
            };
            if reason.is_none() && ack.is_none() {
                // Exit through the same ordered StopStream as Stop sharing.
                lock(&self.status).state = "stopping".into();
                return Ok(());
            }
            {
                let mut status = lock(&self.status);
                selection.config.preset =
                    quality::parse(status.preset).unwrap_or(selection.config.preset);
                // Independent Stop sound wins even if the audio worker hasn't joined yet.
                if status.sound.status() != "on" || !status.consent.available() {
                    selection.audio = sound::Scope::VideoOnly;
                }
                status.sound = sound::Live::Off;
                status.consent = selection.audio.clone();
                status.resume_sound = selection.audio.available();
                status.fps = 0.;
                status.bitrate = 0.;
                status.limit = None;
            }
            drop(session);
            self.handle
                .pause_stream(track)
                .await
                .map_err(|e| e.to_string())?;
            // Capture can report loss just before the window manager
            // reports the minimize. Recheck after the relay round trip.
            let reason = if capture_ended && reason == Some("failed") && kind == SourceKind::Window
            {
                selection.unavailable().or(reason)
            } else {
                reason
            };
            {
                let mut status = lock(&self.status);
                if status.state == "stopping" {
                    return Ok(());
                }
                status.paused(reason);
                // Only share_privacy clears its transition after the reply.
                // Otherwise the old pause can clear a newer resume's cancel token.
            }
            while let Ok(change) = changes.try_recv() {
                let _ = change.done.send(Err("Sharing paused.".into()));
            }
            if let Some(reply) = ack {
                let _ = reply.send(Ok(()));
            }
            let Some((resumed, next, reply)) =
                self.wait_for_resume(track, selection, &mut actions).await?
            else {
                return Ok(());
            };
            (session, selection, ready) = (resumed, next, reply);
        }
    }

    async fn open(
        &self,
        selection: &Selection,
        resume: Option<u32>,
    ) -> Result<ScreenShareSession, String> {
        let permitted = || {
            let allowed = {
                let status = lock(&self.status);
                status.state != "stopping"
                    && !status.transition.as_ref().is_some_and(|c| *c.borrow())
            };
            allowed
                && selection.unavailable().is_none()
                && ss_client_core::authority::can_publish(
                    &self.store.read(),
                    self.channel,
                    self.connection,
                )
        };
        if !permitted() {
            return Err("The source is unavailable.".into());
        }
        // The source may close after publication but before the first encoded frame.
        tokio::select! {
            biased;
            _ = selection.loss() => Err("The source is unavailable.".into()),
            result = async {
                let mut session = selection.audio.start(
                    self.handle.clone(), selection.config.clone(), resume, permitted,
                ).await?;
                while session.stats().frames == 0 {
                    session.publish_next().await?;
                }
                Ok::<_, ScreenShareError>(session)
            } => result.inspect_err(|_| self.app.state::<Sharing>().capabilities.invalidate())
                .map_err(|e| e.to_string()),
        }
    }

    async fn wait_for_resume(
        &self,
        track: u32,
        selection: Selection,
        actions: &mut mpsc::Receiver<Command>,
    ) -> Result<Option<(ScreenShareSession, Selection, Option<Reply>)>, String> {
        let mut events = self
            .app
            .state::<crate::state::AppState>()
            .client(&self.server)
            .ok_or("Disconnected.")?
            .subscribe();
        let mut timer = tokio::time::interval(Duration::from_millis(300));
        loop {
            let (next, reply, mut cancel) = tokio::select! {
                cmd = actions.recv() => match cmd.ok_or("Share ended.")? {
                    Command::Pause(reply) => {
                        let _ = reply.send(Ok(()));
                        continue;
                    }
                    Command::Resume(next, reply, cancel) => (next, Some(reply), cancel),
                },
                event = events.recv() => {
                    match event {
                        Ok(ss_client_core::ClientEvent::SubscriberHint { track: id, viewer_count, .. }) if track == id =>
                            lock(&self.status).viewers = viewer_count,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return Err("Disconnected.".into()),
                        _ => {}
                    }
                    continue;
                }
                _ = timer.tick() => {
                    if !self.store.read().tracks.contains_key(&track) { return Err("Share ended.".into()); }
                    let reason = selection.unavailable();
                    let mut status = lock(&self.status);
                    // Games can minimize or stop producing frames just before exiting.
                    if status.should_end_on_loss(reason) {
                        status.state = "stopping".into();
                        return Ok(None);
                    }
                    let Some(cancel) = status.observe_source(reason) else { continue };
                    (None, None, cancel)
                }
            };
            let next = if let Some(replacement) = next {
                *replacement
            } else {
                if (lock(&self.status).reason == Some("closed")
                    || selection.unavailable().is_some())
                    && let Some(reply) = reply
                {
                    let _ = reply.send(Err("Choose another source.".into()));
                    continue;
                }
                // Keep the original selection intact if opening it fails.
                let mut original = selection.clone();
                if let Some(preset) = lock(&self.status).resume_preset {
                    original.config.preset = quality::parse(preset).map_err(|e| e.message)?;
                }
                original
            };
            let result = tokio::select! {
                biased;
                _ = cancel.changed() => Err("Cancelled.".into()),
                result = self.open(&next, Some(track)) => result,
            };
            match result {
                Ok(session) => return Ok(Some((session, next, reply))),
                Err(e) => {
                    // The resume request may already have reached the relay.
                    self.handle
                        .pause_stream(track)
                        .await
                        .map_err(|e| e.to_string())?;
                    if let Some(reply) = reply {
                        let mut status = lock(&self.status);
                        if status.reason.is_none() && !*cancel.borrow() {
                            status.reason = Some("failed");
                        }
                        let _ = reply.send(Err(e));
                    } else {
                        let reason = selection.unavailable();
                        lock(&self.status).restore_failed(reason);
                    }
                }
            }
        }
    }

    async fn frames(
        &self,
        session: &mut ScreenShareSession,
        changes: &mut mpsc::Receiver<quality::Change>,
    ) -> Result<(), ScreenShareError> {
        let mut preview = super::preview::Preview::new(&self.status);
        let mut meter = quality::Meter::new();
        let sharing = self.app.state::<Sharing>();
        loop {
            tokio::select! {
                Some(change) = changes.recv() => {
                    let result = session.change_quality(change.preset).await.inspect_err(|_| sharing.capabilities.invalidate());
                    if matches!(result, Err(
                        ScreenShareError::Stream(_) | ScreenShareError::Reconnected |
                        ScreenShareError::Video(ss_video::Error::SourceEnded)
                    )) {
                        return result;
                    }
                    if result.is_ok() {
                        meter = quality::Meter::new();
                        let mut status = lock(&self.status);
                        status.preset = quality::name(change.preset);
                        status.fps = 0.;
                        status.bitrate = 0.;
                        status.limit = None;
                    }
                    let _ = change.done.send(result.map_err(|e| e.to_string()));
                }
                () = preview.changed() => continue,
                frame = session.read_picture() => {
                    let picture = frame?;
                    preview.draw(&picture);
                    session.publish_picture(picture).await?;
                }
            }
            let mut status = lock(&self.status);
            status.viewers = session.subscriber_hint().viewer_count;
            status.encoder = session.stats();
            meter.sample(&mut status, session.rate_reason(), &sharing.performance);
            status.renditions = renditions(&status.encoder, session.low_viewers());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_closure_ends_publication() {
        assert_eq!(pause_reason(SourceKind::Window, Some("closed"), None), None);
        assert_eq!(
            pause_reason(
                SourceKind::Window,
                Some("closed"),
                Some(&ss_video::Error::MissingKeyframe)
            ),
            None
        );
    }

    #[test]
    fn capture_ending_before_the_minimize_event_keeps_the_window_share() {
        let ended = Some(&ss_video::Error::SourceEnded);
        let reason = pause_reason(SourceKind::Window, None, ended);
        assert_eq!(reason, Some("failed"));
        let mut status = ShareView {
            kind: Some(SourceKind::Window),
            ..Default::default()
        };
        status.paused(reason);
        assert!(!status.should_end_on_loss(Some("minimized")));
        assert!(!status.should_end_on_loss(None));
        assert!(status.should_end_on_loss(Some("closed")));
        assert_eq!(pause_reason(SourceKind::Portal, None, ended), None);
    }

    #[test]
    fn recoverable_capture_loss_still_pauses() {
        let ended = Some(&ss_video::Error::SourceEnded);
        for reason in ["minimized", "access"] {
            assert_eq!(
                pause_reason(SourceKind::Window, Some(reason), ended),
                Some(reason)
            );
        }
        assert_eq!(
            pause_reason(SourceKind::Display, Some("closed"), ended),
            Some("closed")
        );
        assert_eq!(
            pause_reason(
                SourceKind::Window,
                None,
                Some(&ss_video::Error::MissingKeyframe)
            ),
            Some("failed")
        );
    }

    #[test]
    fn only_restoring_an_automatically_minimized_window_requests_resume() {
        let mut status = ShareView {
            kind: Some(SourceKind::Window),
            ..Default::default()
        };
        for reason in [None, Some("access"), Some("failed")] {
            status.paused(reason);
            assert!(status.observe_source(Some("minimized")).is_none());
            assert!(status.observe_source(None).is_none());
        }
        status.paused(Some("minimized"));
        assert!(status.observe_source(Some("access")).is_none());
        assert!(status.observe_source(None).is_none());
        status.paused(Some("minimized"));
        status.resume_preset = Some("720p30");
        assert!(status.observe_source(Some("minimized")).is_none());
        assert!(status.observe_source(None).is_some());
        assert_eq!(status.resume_preset, Some("720p30"));
        assert!(status.transition.is_some());
        assert!(status.observe_source(None).is_none());
        status.restore_failed(Some("minimized"));
        assert!(status.observe_source(None).is_some());
        status.restore_failed(None);
        assert!(status.observe_source(None).is_none());
        assert_eq!(status.reason, Some("failed"));
        assert!(status.transition.is_none());
    }

    #[test]
    fn a_pause_requested_during_minimization_wins_over_restore() {
        let mut status = ShareView {
            kind: Some(SourceKind::Window),
            transition: Some(watch::channel(false).0),
            ..Default::default()
        };
        status.paused(Some("minimized"));
        status.transition = None;
        assert!(status.observe_source(None).is_none());
        assert!(!status.should_end_on_loss(Some("closed")));
    }

    #[test]
    fn window_closure_during_an_automatic_pause_stops_unless_switching() {
        let mut status = ShareView {
            server: "night".into(),
            kind: Some(SourceKind::Window),
            ..Default::default()
        };
        status.paused(None);
        assert!(!status.should_end_on_loss(Some("closed")));
        let old = status.id.clone();
        status.paused(Some("minimized"));
        let current = status.id.clone();
        assert!(!status.should_end_on_loss(Some("minimized")));
        assert!(status.begin_switch("night", &old).is_err());
        assert!(status.begin_switch("day", &current).is_err());
        assert!(status.should_end_on_loss(Some("closed")));
        status.begin_switch("night", &current).unwrap();
        assert!(status.observe_source(None).is_none());
        assert!(!status.should_end_on_loss(Some("closed")));
    }
}
