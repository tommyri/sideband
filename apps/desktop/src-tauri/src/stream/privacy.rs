//! The capture worker owns transitions. No native capture session survives a pause.
use super::{
    ApiError, Id, Publisher, ScreenShareError, ShareView, Sharing, error, identity::Identity, lock,
    quality, renditions, sound,
};
use ss_client_core::media::ScreenShareSession;
use ss_video::{PublisherConfig, SourceKind};
use std::time::Duration;
use tauri::{Manager, State};
use tokio::sync::{mpsc, oneshot};

type Reply = oneshot::Sender<Result<(), String>>;
pub(super) enum Command {
    Pause(Reply),
    Resume(
        Option<Box<Selection>>,
        Reply,
        tokio::sync::watch::Receiver<bool>,
    ),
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
        Ok(Self {
            config: PublisherConfig {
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
        status.quality = self.quality.clone();
        status.cursor = self.config.cursor;
        status.reason = None;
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
    let (cancel, cancelled) = tokio::sync::watch::channel(false);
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
                selection.live(&mut status, &session);
            }
            if let Some(reply) = ready.take() {
                let _ = reply.send(Ok(()));
            }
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
                reason = selection.loss() => (Some(reason), None),
                result = self.frames(&mut session, &mut changes) => match result {
                    Err(ScreenShareError::Video(_)) =>
                        (Some(selection.unavailable().unwrap_or("failed")), None),
                    Err(other) => return Err(other.to_string()),
                    Ok(()) => return Ok(()),
                },
            };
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
                status.reason = reason;
            }
            drop(session);
            self.handle
                .pause_stream(track)
                .await
                .map_err(|e| e.to_string())?;
            {
                let mut status = lock(&self.status);
                if status.state == "stopping" {
                    return Ok(());
                }
                status.id = Id::generate().to_string();
                status.state = "paused".into();
                // Only share_privacy clears its transition after the reply.
                // Otherwise the old pause can clear a newer resume's cancel token.
            }
            while let Ok(change) = changes.try_recv() {
                let _ = change.done.send(Err("Sharing paused.".into()));
            }
            if let Some(reply) = ack {
                let _ = reply.send(Ok(()));
            }
            (session, selection, ready) =
                self.wait_for_resume(track, selection, &mut actions).await?;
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
        let mut session = tokio::select! {
            biased;
            _ = selection.loss() => return Err("The source is unavailable.".into()),
            session = selection.audio.start(
                self.handle.clone(), selection.config.clone(), resume, permitted,
            ) => session.inspect_err(|_| self.app.state::<Sharing>().capabilities.invalidate()).map_err(|e| e.to_string())?,
        };
        while session.stats().frames == 0 {
            session
                .publish_next()
                .await
                .inspect_err(|_| self.app.state::<Sharing>().capabilities.invalidate())
                .map_err(|e| e.to_string())?;
        }
        Ok(session)
    }

    async fn wait_for_resume(
        &self,
        track: u32,
        selection: Selection,
        actions: &mut mpsc::Receiver<Command>,
    ) -> Result<(ScreenShareSession, Selection, Option<Reply>), String> {
        let mut events = self
            .app
            .state::<crate::state::AppState>()
            .client(&self.server)
            .ok_or("Disconnected.")?
            .subscribe();
        let mut timer = tokio::time::interval(Duration::from_millis(300));
        loop {
            let action = tokio::select! {
                cmd = actions.recv() => cmd.ok_or("Share ended.")?,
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
                    if status.reason != Some("closed") {
                        status.reason = reason.or(status.reason.filter(|r| *r == "failed"));
                    }
                    continue;
                }
            };
            let (next, reply, mut cancel) = match action {
                Command::Pause(reply) => {
                    let _ = reply.send(Ok(()));
                    continue;
                }
                Command::Resume(next, reply, cancel) => (next, reply, cancel),
            };
            if next.is_none()
                && (lock(&self.status).reason == Some("closed")
                    || selection.unavailable().is_some())
            {
                let _ = reply.send(Err("Choose another source.".into()));
                continue;
            }
            let next = next.map_or_else(|| selection.clone(), |next| *next);
            let result = tokio::select! {
                biased;
                _ = cancel.changed() => Err("Cancelled.".into()),
                result = self.open(&next, Some(track)) => result,
            };
            match result {
                Ok(session) => return Ok((session, next, Some(reply))),
                Err(e) => {
                    // The resume request may already have reached the relay.
                    self.handle
                        .pause_stream(track)
                        .await
                        .map_err(|e| e.to_string())?;
                    let mut status = lock(&self.status);
                    if status.reason.is_none() && !*cancel.borrow() {
                        status.reason = Some("failed");
                    }
                    let _ = reply.send(Err(e));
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
