//! Sends webhook posts that waited as a group.
//!
//! A group is removed and its message stored in one transaction, so a
//! restart neither loses it nor posts it twice. One whose time passed while
//! the server was down goes out when it starts.

use std::{sync::Arc, time::Duration};

use sqlx::Connection;
use ss_core::{Id, Timestamp};
use tokio::sync::watch;

use super::{
    Error,
    webhooks::{Outgoing, Webhooks, audit, live_target},
};
use crate::{
    db::{self, waiting},
    posts,
};

/// Longest sleep, so a changed system clock is noticed.
const LONGEST_SLEEP: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(10);

impl Webhooks {
    /// Runs until the server stops or is dropped, like the upload sweep.
    pub(crate) fn start_groups(self: &Arc<Self>, mut stop: watch::Receiver<bool>) {
        let webhooks = Arc::clone(self);
        tokio::spawn(async move {
            tokio::select! {
                biased;
                _ = stop.changed() => {}
                () = webhooks.send_groups() => {}
            }
        });
    }

    async fn send_groups(&self) {
        loop {
            let delay = self
                .send_due(Timestamp::now())
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "waiting posts were not sent");
                    RETRY
                });
            tokio::select! {
                () = tokio::time::sleep(delay.min(LONGEST_SLEEP)) => {}
                () = self.waiting.notified() => {}
            }
        }
    }

    /// Posts every group whose time has come, and returns how long until the
    /// next one. A group is one post under the webhook's limit: over it, it
    /// waits for its turn.
    pub(super) async fn send_due(&self, now: Timestamp) -> Result<Duration, Error> {
        let groups = {
            let mut conn = self.perms.pool().read().await?;
            waiting::all(&mut conn).await?
        };
        let mut next = LONGEST_SLEEP;
        for group in groups {
            let left = group.post_at.saturating_sub(now.as_millis());
            if let Ok(left) = u64::try_from(left)
                && left > 0
            {
                // In order of time, so the rest are later.
                next = next.min(Duration::from_millis(left));
                break;
            }
            if let Err(wait) = self.posts.check(&group.webhook_id) {
                next = next.min(wait);
                continue;
            }
            // One group that can't be sent must not hold up the others.
            if let Err(error) = self.send_group(group.id, Some(now), None).await {
                tracing::warn!(%error, group = %group.id, "a waiting group was not sent");
                next = next.min(RETRY);
            }
        }
        Ok(next)
    }

    /// Posts one group. `None` when there is nothing to post: it is gone, a
    /// new post made it wait longer than `due`, or its channel is. `sender` is the manager
    /// who sent it early.
    pub(super) async fn send_group(
        &self,
        id: Id,
        due: Option<Timestamp>,
        sender: Option<Id>,
    ) -> Result<Option<Id>, Error> {
        let mut conn = self.perms.pool().write().await;
        let mut tx = conn.begin().await.map_err(db::Error::from)?;
        let Some(group) = waiting::get(&mut tx, id).await? else {
            return Ok(None);
        };
        if due.is_some_and(|due| group.post_at > due.as_millis()) {
            return Ok(None);
        }
        let webhook = match live_target(&mut tx, group.webhook_id).await {
            Ok(webhook) => webhook,
            Err(Error::NotFound(_) | Error::Invalid(_)) => {
                waiting::drop_group(&mut tx, id).await?;
                tx.commit().await.map_err(db::Error::from)?;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let (newest, lines) = waiting::take(&mut tx, id).await?;
        let (together, content) =
            posts::together(&group.name, &newest.label, lines, newest.content);
        let card = if newest.card.is_empty() {
            posts::title_card(&group.name)
        } else {
            newest.card
        };
        if let Some(actor) = sender {
            audit(
                &mut tx,
                actor,
                "webhook.post_now",
                webhook.id,
                &webhook.channel_id,
            )
            .await?;
        }
        let posted = self
            .publish(
                tx,
                &webhook,
                Outgoing {
                    name: newest.username,
                    content,
                    card,
                    topic: newest.topic,
                    group: Some(together),
                    post_id: None,
                    tester: None,
                },
            )
            .await?;
        Ok(Some(posted))
    }
}
