//! The message an app gets when a round is done
//! (`docs/plan/notes/app-data.md#a-post-when-its-done`).
//!
//! Each round gets at most one. It comes when everyone who usually takes part
//! is in, if the app shows who that is anyway, or else when the round has
//! closed. The words are the same each time, so they tell nothing that is
//! sealed.

use std::{sync::Arc, time::Duration};

use sqlx::{Connection, SqliteConnection};
use ss_core::{ChannelKind, Id};
use ss_proto::v1::{self, server_envelope::Msg};

use super::{
    App, regulars,
    rounds::{Round, Rounds, shift},
    rules::{Post, See, Shows},
    watch::Watches,
};
use crate::{
    db::{
        self, NewMessage,
        apps::{self, Place, Posting},
        channels, messages,
        model::AppPost,
        users,
    },
    events::EventBus,
    handlers::messages::to_proto,
    perms::PermissionService,
};

/// Longest sleep, so a changed system clock is noticed.
const LONGEST_SLEEP: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(5);

/// Posts for the apps that someone has given a channel.
pub(crate) struct Posts {
    pub perms: Arc<PermissionService>,
    pub watches: Arc<Watches>,
    pub bus: EventBus,
}

/// One message to send.
struct Due {
    app: Id,
    name: String,
    channel: Id,
    round: String,
    says: String,
}

impl Posts {
    /// Runs until it is dropped.
    pub async fn run(self) {
        loop {
            let sleep = match self.post_due().await {
                Ok(sleep) => sleep,
                Err(error) => {
                    tracing::warn!(%error, "an app's post was not sent");
                    RETRY
                }
            };
            tokio::select! {
                () = tokio::time::sleep(sleep) => {}
                () = self.watches.changed() => {}
            }
        }
    }

    /// Sends what is due. Returns how long until the next round closes.
    async fn post_due(&self) -> Result<Duration, db::Error> {
        let now = self.watches.now();
        let mut sleep = LONGEST_SLEEP;
        let mut waits = Vec::new();
        {
            let mut conn = self.perms.pool().read().await?;
            for posting in apps::posting(&mut conn).await? {
                let Some(app) = App::load(&mut conn, posting.app).await? else {
                    continue;
                };
                if let Some(rounds) = &app.rules.round {
                    let left = rounds.open_at(now).closes - now;
                    sleep = sleep.min(Duration::from_millis(u64::try_from(left).unwrap_or(0)));
                }
                if self.due(&mut conn, &app, posting, now).await?.is_some() {
                    waits.push(posting.app);
                }
            }
        }
        if !waits.is_empty() {
            // An app gets one post at a time, and its next may be due too.
            sleep = Duration::ZERO;
        }
        for app in waits {
            self.post(app).await?;
        }
        Ok(sleep)
    }

    /// The round of `app` that should have its post by now.
    async fn due(
        &self,
        conn: &mut SqliteConnection,
        app: &App,
        posting: Posting,
        now: i64,
    ) -> Result<Option<Due>, db::Error> {
        let (Some(post), Some(rounds)) = (&app.rules.post, &app.rules.round) else {
            return Ok(None);
        };
        let there = channels::get(conn, posting.channel)
            .await?
            .is_some_and(|channel| {
                channel.deleted_at.is_none() && channel.kind == ChannelKind::Text
            });
        if !there {
            return Ok(None);
        }
        let open = rounds.open_at(now);
        // Only the latest one that has closed. After a server has been away
        // for days, nobody wants all of them at once.
        let closed = rounds.round(shift(open.day, -rounds.span()));
        let mut done = None;
        if closed.closes > posting.since
            && !apps::has_posted(conn, app.id, &closed.day.to_string()).await?
            && !self.adders(conn, app, post, closed).await?.is_empty()
        {
            done = Some(closed);
        } else if !apps::has_posted(conn, app.id, &open.day.to_string()).await?
            && self.everyone_is_in(conn, app, post, rounds, open).await?
        {
            done = Some(open);
        }
        Ok(done.map(|round| Due {
            round: round.day.to_string(),
            channel: posting.channel,
            says: post.says.clone(),
            app: app.id,
            name: app.rules.name.clone(),
        }))
    }

    async fn adders(
        &self,
        conn: &mut SqliteConnection,
        app: &App,
        post: &Post,
        round: Round,
    ) -> Result<Vec<Id>, db::Error> {
        let place = Place {
            app: app.id,
            list: &post.about,
            round: &round.day.to_string(),
        };
        let adders = apps::adders(conn, place).await?;
        Ok(adders.into_iter().map(|(user, _)| user).collect())
    }

    /// Whether nobody is waited for in the open round. Without `shows: "who"`
    /// the post would tell on people, and while everything is closed there is
    /// nothing to look at.
    async fn everyone_is_in(
        &self,
        conn: &mut SqliteConnection,
        app: &App,
        post: &Post,
        rounds: &Rounds,
        round: Round,
    ) -> Result<bool, db::Error> {
        let Some(list) = app.rules.lists.get(&post.about) else {
            return Ok(false);
        };
        if list.see == See::Closed || list.shows != Shows::Who {
            return Ok(false);
        }
        let members = users::active_member_ids(conn).await?.into_iter().collect();
        let place = Place {
            app: app.id,
            list: &post.about,
            round: &round.day.to_string(),
        };
        let usual = regulars(conn, &self.perms, app, place, (rounds, round.day), &members).await?;
        if usual.len() < 2 {
            return Ok(false);
        }
        let adders = self.adders(conn, app, post, round).await?;
        Ok(usual.iter().all(|user| adders.contains(user)))
    }

    /// Saves and sends the post of `app`, if it is still due.
    async fn post(&self, app: Id) -> Result<(), db::Error> {
        let mut writer = self.perms.pool().write().await;
        let mut tx = writer.begin().await?;
        // Read again with the writer held, so that a round gets one.
        let posting = apps::posting(&mut tx).await?;
        let Some(posting) = posting.into_iter().find(|posting| posting.app == app) else {
            return Ok(());
        };
        let Some(app) = App::load(&mut tx, app).await? else {
            return Ok(());
        };
        let Some(due) = self.due(&mut tx, &app, posting, self.watches.now()).await? else {
            return Ok(());
        };
        apps::set_posted(&mut tx, due.app, &due.round).await?;
        // Commit and publish under the hold, as `SendMessage` does.
        let hold = self.bus.hold().await;
        let mut stored = messages::insert_rows(
            &mut tx,
            NewMessage {
                channel_id: due.channel,
                author_id: None,
                webhook_id: None,
                webhook_name: Some(due.name),
                content: due.says,
                reply_to: None,
                mentions: Vec::new(),
                mentions_everyone: false,
            },
            self.perms.pool().now(),
            messages::Extras::default(),
        )
        .await?;
        let shows = AppPost {
            app: due.app.to_string(),
            round: due.round,
        };
        messages::set_app_post(&mut tx, &mut stored, shows).await?;
        let wire = to_proto(&mut tx, &stored).await?;
        tx.commit().await?;
        crate::observe::record_message();
        self.bus.publish(
            None,
            Msg::MessageCreated(v1::MessageCreated {
                message: Some(wire),
                nonce: None,
                followed: false,
            }),
        );
        drop(hold);
        Ok(())
    }
}
