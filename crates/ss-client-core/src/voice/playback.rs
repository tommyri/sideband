//! Per-call voice overrides. A snapshot of tracks may be stale by the time
//! the worker receives it. Retain the latest edits independently of that
//! snapshot, including for a friend who rejoins on a different connection.

use super::{VoiceSession, graph::VoiceGraph};
use crate::Error;
use parking_lot::Mutex;
use ss_core::Id;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Default)]
pub(super) struct Mix {
    gain: Option<f32>,
    preview: Option<f32>,
    muted: Option<bool>,
}

impl Mix {
    pub fn effective(self, gain: f32, muted: bool) -> (f32, bool) {
        (
            self.preview.or(self.gain).unwrap_or(gain),
            self.muted.unwrap_or(muted),
        )
    }
}

/// No queue for slider input. The audio worker copies the latest mix only
/// when it changes or a track arrives, without blocking or allocating.
#[derive(Default)]
pub(super) struct Playback {
    changed: AtomicBool,
    mixes: Mutex<BTreeMap<Id, Mix>>,
}

impl Playback {
    pub fn invalidate(&self) {
        self.changed.store(true, Ordering::Release);
    }

    pub fn refresh(&self, graph: &mut VoiceGraph) {
        if self.changed.load(Ordering::Acquire)
            && let Some(mixes) = self.mixes.try_lock()
        {
            graph.apply_playback(&mixes);
            self.changed.store(false, Ordering::Relaxed);
        }
    }

    fn edit(&self, user: Id, apply: impl FnOnce(&mut Mix)) {
        apply(self.mixes.lock().entry(user).or_default());
        self.invalidate();
    }

    pub fn clear_previews(&self) {
        for mix in self.mixes.lock().values_mut() {
            mix.preview = None;
        }
        self.invalidate();
    }

    fn volume(&self, user: Id, percent: u16) -> Result<f32, Error> {
        if percent > 200 {
            self.cancel(user);
            return Err(Error::Voice("user volume must be within 0..=200".into()));
        }
        Ok(f32::from(percent) / 100.0)
    }

    fn cancel(&self, user: Id) {
        if let Some(mix) = self.mixes.lock().get_mut(&user) {
            mix.preview = None;
            self.invalidate();
        }
    }

    pub(super) fn preview(&self, user: Id, percent: u16) -> Result<(), Error> {
        let gain = self.volume(user, percent)?;
        self.edit(user, |mix| mix.preview = Some(gain));
        Ok(())
    }

    async fn save_volume(
        &self,
        user: Id,
        percent: u16,
        save: impl FnOnce(f32) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        let gain = self.volume(user, percent)?;
        let result = tokio::task::spawn_blocking(move || save(gain))
            .await
            .map_err(|error| Error::Storage(error.to_string()))
            .and_then(|saved| saved);
        self.edit(user, |mix| {
            mix.preview = None;
            if result.is_ok() {
                mix.gain = Some(gain);
            }
        });
        result
    }
}

impl VoiceSession {
    fn playback(&self) -> Result<&Playback, Error> {
        self.worker
            .as_ref()
            .map(|w| &w.shared.playback)
            .ok_or(Error::Disconnected)
    }

    /// Adjust one voice for this call without writing preferences or
    /// invalidating the saved member view. Serialize previews and saves.
    pub fn preview_user_volume(&self, user: Id, percent: u16) -> Result<(), Error> {
        self.playback()?.preview(user, percent)
    }

    /// Restore the confirmed level if a slider edit could not be accepted.
    pub fn cancel_user_volume(&self, user: Id) {
        if let Ok(playback) = self.playback() {
            playback.cancel(user);
        }
    }

    /// Persist and apply a remote user's 0–200% volume, reverting any
    /// preview on failure. Local mute is independent of level.
    pub async fn set_user_volume(&self, user: Id, percent: u16) -> Result<(), Error> {
        let storage = self.storage.clone();
        let server = self.server.clone();
        self.playback()?
            .save_volume(user, percent, move |gain| {
                storage.save_user_volume(&server, user, gain)
            })
            .await?;
        self.store.local_playback_changed();
        Ok(())
    }

    /// Persist and apply a local-only mute for a remote user.
    pub async fn set_user_muted(&self, user: Id, muted: bool) -> Result<(), Error> {
        let playback = self.playback()?;
        let storage = self.storage.clone();
        let server = self.server.clone();
        tokio::task::spawn_blocking(move || storage.save_user_muted(&server, user, muted))
            .await
            .map_err(|error| Error::Storage(error.to_string()))??;
        playback.edit(user, |mix| mix.muted = Some(muted));
        self.store.local_playback_changed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::graph::TrackSpec;
    use ss_core::VoiceProfile;
    use std::time::Duration;

    fn mix(playback: &Playback, user: Id) -> (f32, bool) {
        playback
            .mixes
            .lock()
            .get(&user)
            .copied()
            .unwrap_or_default()
            .effective(0.75, false)
    }

    #[tokio::test]
    async fn coalesces_live_volume_and_rolls_back_rejected_or_unsaved_levels() {
        let playback = Playback::default();
        let user = Id::generate();
        let other = Id::generate();
        for step in (0..=200).step_by(5) {
            playback.preview(user, step).unwrap();
        }
        assert_eq!(mix(&playback, user), (2.0, false));
        assert_eq!(mix(&playback, other), (0.75, false));
        assert!(playback.preview(user, 201).is_err());
        assert_eq!(mix(&playback, user), (0.75, false));

        playback.save_volume(user, 65, |_| Ok(())).await.unwrap();
        playback.preview(user, 0).unwrap();
        assert_eq!(mix(&playback, user), (0.0, false));
        let failed = playback
            .save_volume(user, 0, |_| Err(Error::Storage("disk full".into())))
            .await;
        assert!(failed.is_err());
        assert_eq!(mix(&playback, user), (0.65, false));
        playback.preview(user, 150).unwrap();
        playback.clear_previews();
        assert_eq!(mix(&playback, user), (0.65, false));

        playback.edit(user, |mix| mix.muted = Some(true));
        playback.preview(user, 100).unwrap();
        playback.save_volume(user, 100, |_| Ok(())).await.unwrap();
        assert_eq!(mix(&playback, user), (1.0, true));
        playback.edit(user, |mix| mix.muted = Some(false));
        assert_eq!(mix(&playback, user), (1.0, false));
    }

    #[test]
    fn live_mix_targets_one_friend_across_tracks_and_refreshes() {
        let playback = Playback::default();
        let user = Id::generate();
        let other = Id::generate();
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
        let track = |id, user| TrackSpec {
            id,
            user,
            conn: Id::generate(),
            gain: 0.75,
            muted: false,
        };
        graph.sync_tracks(
            &[track(1, user), track(2, user), track(3, other)],
            Duration::ZERO,
        );
        playback.preview(user, 150).unwrap();
        playback.refresh(&mut graph);
        assert_eq!(graph.track_mix(1), (1.5, false));
        assert_eq!(graph.track_mix(2), (1.5, false));
        assert_eq!(graph.track_mix(3), (0.75, false));
        graph.sync_tracks(&[track(4, user)], Duration::ZERO);
        playback.invalidate();
        playback.refresh(&mut graph);
        assert_eq!(graph.track_mix(4), (1.5, false));
        playback.cancel(user);
        playback.refresh(&mut graph);
        assert_eq!(graph.track_mix(4), (0.75, false));
    }
}
