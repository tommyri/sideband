//! Server-owned upload expiry. A wakeup after a policy change or manual
//! removal picks up work immediately. The periodic pass also recovers work
//! left in the durable unlink queue on a previous run.
use crate::{
    db::{
        self,
        retention::{self, Reason},
    },
    events::EventBus,
    handlers::messages::to_proto,
};
use ss_core::{Id, Timestamp};
use ss_proto::v1::{self, server_envelope::Msg};
use std::time::Duration;
use tokio::sync::watch;

use super::Store;

const BATCH: u32 = 64;

impl Store {
    /// The shutdown receiver belongs to the server, not the file store. The
    /// task cannot keep its own sender alive when the server is dropped.
    pub(crate) fn start_expiry(&self, bus: EventBus, mut stop: watch::Receiver<bool>) {
        let store = self.clone();
        tokio::spawn(async move {
            tokio::select! {
                biased;
                _ = stop.changed() => {}
                () = store.sweep_loop(&bus) => {}
            }
        });
    }

    /// Coalesce requests and keep one wakeup if a sweep is in progress.
    pub fn request_sweep(&self) {
        self.inner.sweep.notify_one();
    }

    async fn sweep_loop(&self, bus: &EventBus) {
        let pool = &self.inner.pool;
        loop {
            let more = expire_batch(pool, bus).await.unwrap_or_else(|error| {
                tracing::warn!(%error, "upload expiry failed");
                false
            });
            // A cleanup in an earlier process may still need its files
            // unlinked even if the current policy has since become Forever.
            let unlinked = retention::unlink_pending(pool, self.data_dir(), BATCH)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "upload unlink failed");
                    0
                });
            let delay = if more || unlinked == BATCH as usize {
                Duration::from_millis(50)
            } else {
                Duration::from_secs(60)
            };
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                () = self.inner.sweep.notified() => {}
            }
        }
    }
}

async fn expire_batch(pool: &db::Pool, bus: &EventBus) -> Result<bool, db::Error> {
    let mut writer = pool.write().await;
    let mut tx = sqlx::Connection::begin(&mut *writer).await?;
    let Some(period) = retention::policy(&mut tx).await?.period else {
        return Ok(false);
    };
    let cutoff = retention::cutoff(period, Timestamp::now().as_millis())?;
    let ids = retention::due(&mut tx, cutoff, BATCH).await?;
    if ids.is_empty() {
        return Ok(false);
    }
    let messages = retention::retire(&mut tx, &ids, Reason::Expired).await?;
    tx.commit().await?;
    drop(writer);
    publish_retired(pool, bus, &messages).await;
    Ok(ids.len() == BATCH as usize)
}

/// Publish after committing and releasing the caller's writer. Each update
/// goes through the normal channel and DM visibility filter in `deliver`.
/// A notification failure must not report an already committed removal as
/// a failed operation. A fresh history read always has the retired metadata.
pub(crate) async fn publish_retired(pool: &db::Pool, bus: &EventBus, messages: &[Id]) {
    for &id in messages {
        if !bus.has_subscribers() {
            return;
        }
        if let Err(error) = publish_one(pool, bus, id).await {
            tracing::warn!(%error, "could not publish upload removal");
        }
    }
}

async fn publish_one(pool: &db::Pool, bus: &EventBus, id: Id) -> Result<(), db::Error> {
    // Same ordering as link previews. Re-read after the removal, and hold
    // the writer only for this message so an edit or soft delete can never
    // land between our visibility check and publication.
    let mut writer = pool.write().await;
    if let Some(message) = db::messages::get(&mut writer, id).await?
        && message.deleted_at.is_none()
    {
        let message = to_proto(&mut writer, &message).await?;
        bus.publish(
            None,
            Msg::MessageUpdated(v1::MessageUpdated {
                message: Some(message),
                nonce: None,
            }),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
