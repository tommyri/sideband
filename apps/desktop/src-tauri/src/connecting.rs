//! Connection attempts in flight. An attempt waits for the network and the
//! credential store without holding a lock, so anything that ends it
//! (disconnecting, removing the server, quitting) says so here instead of
//! waiting for it.
use crate::{commands::api_error, state::lock, types::ApiError};
use ss_client_core::Error as ClientError;
use ss_net::pins::ServerId;
use std::{collections::BTreeMap, sync::Arc};
use tokio::sync::{Mutex, OwnedMutexGuard, watch};

/// What has been cancelled so far. Attempts compare it with what they saw
/// when they began, so a cancellation can never be missed.
#[derive(Default)]
struct Ended {
    servers: BTreeMap<ServerId, u64>,
    /// The startup attempt that was cancelled last.
    startup: String,
    quitting: bool,
}

#[derive(Default)]
pub(crate) struct Attempts {
    ended: watch::Sender<Ended>,
    turns: std::sync::Mutex<BTreeMap<ServerId, Arc<Mutex<()>>>>,
}

impl Attempts {
    /// Register an attempt. Call this first: only cancellations that come
    /// after it end the attempt.
    pub fn begin(&self, server: &ServerId, startup: Option<String>) -> Attempt {
        let ended = self.ended.subscribe();
        let since = ended.borrow().servers.get(server).copied();
        Attempt {
            ended,
            server: server.clone(),
            since,
            startup,
        }
    }

    /// Attempts for one server run one at a time, in the order they came, so
    /// the latest choice of profile is the one that stays. Other servers
    /// don't wait.
    pub async fn turn(&self, server: &ServerId) -> OwnedMutexGuard<()> {
        let turn = lock(&self.turns).entry(server.clone()).or_default().clone();
        turn.lock_owned().await
    }

    /// End every attempt for `server` that has begun, waiting or running.
    pub fn cancel(&self, server: &ServerId) {
        self.ended.send_modify(|ended| {
            *ended.servers.entry(server.clone()).or_default() += 1;
        });
    }

    /// End one startup attempt, also if its request has yet to arrive.
    pub fn cancel_startup(&self, attempt: &str) {
        self.ended
            .send_modify(|ended| attempt.clone_into(&mut ended.startup));
    }

    /// The app is quitting: end every attempt, now and later. Returns whether
    /// any was in flight.
    pub fn quit(&self) -> bool {
        self.ended.send_modify(|ended| ended.quitting = true);
        self.ended.receiver_count() > 0
    }
}

pub(crate) struct Attempt {
    ended: watch::Receiver<Ended>,
    server: ServerId,
    since: Option<u64>,
    startup: Option<String>,
}

impl Attempt {
    fn is_over(&self, ended: &Ended) -> bool {
        ended.quitting
            || ended.servers.get(&self.server).copied() != self.since
            || self.startup.as_ref() == Some(&ended.startup)
    }

    /// Fails once the attempt was cancelled. Check again under the lock that
    /// guards what is about to change.
    pub fn check(&self) -> Result<(), ApiError> {
        if self.is_over(&self.ended.borrow()) {
            return Err(api_error(ClientError::Disconnected));
        }
        Ok(())
    }

    pub async fn cancelled(&self) {
        // An error means the app state is gone, which ends the attempt too.
        let _ = self
            .ended
            .clone()
            .wait_for(|ended| self.is_over(ended))
            .await;
    }

    /// Wait for `work` unless the attempt is cancelled first. That drops
    /// `work`, which closes a connection it holds. Never use it for a write
    /// that must finish once it has started.
    pub async fn run<T>(
        &self,
        work: impl Future<Output = Result<T, ApiError>>,
    ) -> Result<T, ApiError> {
        tokio::select! {
            biased;
            () = self.cancelled() => Err(api_error(ClientError::Disconnected)),
            result = work => result,
        }
    }

    /// Wait for a lock or a turn unless the attempt is cancelled first.
    pub async fn wait<T>(&self, turn: impl Future<Output = T>) -> Result<T, ApiError> {
        self.run(async { Ok(turn.await) }).await
    }
}

#[cfg(test)]
mod tests;
