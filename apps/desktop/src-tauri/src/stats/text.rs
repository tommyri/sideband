//! Ask each connected server to count what the member wrote there. A server
//! has the messages, so nothing is lost while the app is closed, and the time
//! before stats existed counts too.
use super::{Settings, Stats, blocking, edit, names, parts, read_month, storage};
use crate::{
    profile::{selection, stats_owner},
    state::{AppState, lock},
    types::ApiError,
};
use ss_client_core::{
    Client, ConnectionState, Error,
    stats::{TextMonth, text_due},
};
use ss_core::Id;
use std::{
    collections::BTreeMap,
    ops::Range,
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

const LOOK_EVERY: Duration = Duration::from_secs(30);
/// How often to work out which months to ask one server about.
const CHECK_EVERY: Duration = Duration::from_secs(600);
/// Between two questions, so that years of history are no burden.
const PAUSE: Duration = Duration::from_millis(500);

/// When each profile last looked at each server.
#[derive(Default)]
pub(super) struct Checks(BTreeMap<(String, String), Check>);

struct Check {
    at: Instant,
    failed: bool,
}

/// Months to ask a server about.
struct Due {
    /// The key ID of the profile that asks.
    owner: String,
    months: Vec<(String, Range<i64>)>,
}

/// One server a profile is signed in to.
pub(crate) struct Source {
    profile: String,
    server: String,
    client: Arc<Client>,
}

impl Stats {
    /// Look at every server again at the next chance.
    pub(super) fn count_text_soon(&self, profile: &str) {
        lock(&self.checks).0.retain(|(p, _), _| p != profile);
    }

    /// Whether it is time to look at `server` again. Counts as started.
    pub(super) fn text_check_due(&self, profile: &str, server: &str, now: Instant) -> bool {
        let mut checks = lock(&self.checks);
        let key = (profile.to_owned(), server.to_owned());
        let last = checks.0.get(&key);
        if last.is_some_and(|last| now.duration_since(last.at) < CHECK_EVERY) {
            return false;
        }
        let failed = last.is_some_and(|last| last.failed);
        checks.0.insert(key, Check { at: now, failed });
        true
    }

    /// Returns whether counting on this server starts to fail.
    pub(super) fn text_checked(&self, profile: &str, server: &str, failed: bool) -> bool {
        lock(&self.checks)
            .0
            .get_mut(&(profile.to_owned(), server.to_owned()))
            .is_some_and(|last| !std::mem::replace(&mut last.failed, failed) && failed)
    }

    /// The months to ask `server` about. `joined` is when the member did.
    fn text_months(
        &self,
        profile: &str,
        server: &str,
        joined: i64,
        now: i64,
    ) -> Result<Option<Due>, ApiError> {
        let _writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, profile)?;
        if !Settings::read(&path).counts_text() {
            return Ok(None);
        }
        let Some(owner) = stats_owner(&path)? else {
            return Ok(None);
        };
        // The member's other computers ask too. One answer is enough.
        let mut known = BTreeMap::<String, (i64, i64)>::new();
        for (id, file) in parts(&path, &owner.computer).map_err(storage)? {
            let Ok(Some(mut month)) = read_month(&file).map_err(storage)? else {
                continue;
            };
            if let Some(text) = month.text.remove(server) {
                let latest = known.entry(id.month().to_owned()).or_default();
                if latest.1 < text.read {
                    *latest = (text.from, text.read);
                }
            }
        }
        let cleared = owner.cleared.unwrap_or(0);
        Ok(Some(Due {
            owner: owner.key_id,
            months: text_due(joined, now, cleared, |month| known.get(month).copied()),
        }))
    }

    /// Keep an answer, unless the member has turned recording off or deleted
    /// their stats since the question. Returns whether to go on.
    fn save_text(
        &self,
        source: &Source,
        owner: &str,
        month: &str,
        text: TextMonth,
    ) -> Result<bool, ApiError> {
        let _writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, &source.profile)?;
        let wanted = Settings::read(&path).counts_text()
            && stats_owner(&path)?.is_some_and(|now| {
                now.key_id == owner && now.cleared.is_none_or(|cleared| text.from >= cleared)
            });
        if wanted {
            let names = names(
                &source.client.state().read(),
                text.counts.room_ids(),
                text.counts.people(),
            );
            edit(&path, month, |saved| {
                saved.save_text(&source.server, text, names);
            })
            .map_err(storage)?;
        }
        Ok(wanted)
    }
}

/// Every connected server with a local profile.
pub(crate) fn sources(state: &AppState) -> Vec<Source> {
    let servers: Vec<_> = {
        let clients = state.clients();
        clients.iter().map(|(server, _)| server.clone()).collect()
    };
    let clients = state.clients();
    servers
        .into_iter()
        .filter_map(|server| {
            let session = clients.session(&server)?;
            let connected = session.client.state().read().connection == ConnectionState::Connected;
            connected.then_some(())?;
            Some(Source {
                profile: session.profile_id.clone()?,
                server: server.as_str().into(),
                client: Arc::clone(&session.client),
            })
        })
        .collect()
}

/// When the member joined. Their ID holds the time it was made.
fn joined(client: &Client) -> Option<i64> {
    let store = client.state();
    let store = store.read();
    let id = Id::try_from(store.own_user.as_ref()?.id.as_ref()).ok()?;
    i64::try_from(id.timestamp_ms()).ok()
}

/// Ask one server about every month since `joined` that is due.
pub(crate) async fn count(
    state: &AppState,
    source: &Arc<Source>,
    joined: i64,
) -> Result<(), ApiError> {
    let asking = Arc::clone(source);
    let due = blocking(state, move |stats| {
        let now = chrono::Utc::now().timestamp_millis();
        stats.text_months(&asking.profile, &asking.server, joined, now)
    })
    .await?;
    let Some(Due { owner, months }) = due else {
        // Look again as soon as the member turns it on.
        return Ok(());
    };
    for (month, time) in months {
        let read = chrono::Utc::now().timestamp_millis();
        let from = time.start;
        let counts = match source.client.text_stats(time).await {
            Ok(Some(counts)) => counts,
            // The server is older than this, or the connection was lost.
            Ok(None) | Err(Error::Disconnected) => return Ok(()),
            Err(error) => return Err(storage(error)),
        };
        let text = TextMonth { from, read, counts };
        let (answered, owner) = (Arc::clone(source), owner.clone());
        let wanted = blocking(state, move |stats| {
            stats.save_text(&answered, &owner, &month, text)
        })
        .await?;
        if !wanted {
            return Ok(());
        }
        tokio::time::sleep(PAUSE).await;
    }
    Ok(())
}

/// Look at every connected server that is due.
pub(super) async fn count_all(state: &AppState) {
    for source in sources(state) {
        let recorder = &state.stats;
        if !recorder.text_check_due(&source.profile, &source.server, Instant::now()) {
            continue;
        }
        let source = Arc::new(source);
        let failed = match joined(&source.client) {
            Some(joined) => count(state, &source, joined).await.is_err(),
            None => false,
        };
        if recorder.text_checked(&source.profile, &source.server, failed) {
            state
                .diagnostics
                .record("Couldn’t count messages for stats");
        }
    }
}

/// Count for as long as the app runs.
pub(crate) async fn watch(app: AppHandle) {
    let mut tick = tokio::time::interval(LOOK_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        count_all(&app.state::<AppState>()).await;
    }
}
