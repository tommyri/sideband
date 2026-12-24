//! Messages missed while offline: a channel is not up to date until its
//! catch-up page has loaded, and a failed catch-up is tried again.

use super::{
    Client, ClientEvent, ConnectionState, Credentials, Duration, Id, JoinHandle, Permissions,
    Throttle, WAIT, World, broadcast, db, https_with, named, own_id, post, timeout, until, v1,
    wire,
};
use std::{sync::Arc, time::Instant};

/// A member with cached messages, whose server's HTTPS port can be made to
/// fail while its live connection works.
struct Away {
    world: World,
    https: Arc<Throttle>,
    task: JoinHandle<()>,
    owner: Client,
    member: Client,
    events: broadcast::Receiver<ClientEvent>,
    general: Id,
}

impl Away {
    async fn new() -> Self {
        let mut world = World::new().await;
        let https = Arc::new(Throttle::default());
        let (port, task) = https_with(&world, false, Some(https.clone())).await;
        world.address.https_port = port;
        let owner = world.owner().await;
        let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
        let member = world.guest(&owner).await;
        let events = member.subscribe();
        // The channel is open and loaded, up to its newest message.
        let _ = owner.send_message(post(general, "before")).await.unwrap();
        let _ = member.load_older(general, None).await.unwrap();
        let mut away = Self {
            world,
            https,
            task,
            owner,
            member,
            events,
            general,
        };
        away.until_shown(&["before"], true).await;
        away
    }

    /// Restarts the server and stores `missed` before the member is back.
    async fn miss(&mut self, missed: &[&str]) {
        self.world.restart().await;
        self.owner = Client::connect_with_storage(
            self.world.address.clone(),
            Credentials::Saved,
            self.world.pins.clone(),
            self.world.storage.clone(),
        )
        .await
        .unwrap();
        for content in missed {
            let _ = self
                .owner
                .send_message(post(self.general, content))
                .await
                .unwrap();
            // Message ids only sort by time across different milliseconds.
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        assert_ne!(
            self.member.state().read().connection,
            ConnectionState::Connected,
            "the member was back too soon to miss anything"
        );
    }

    async fn until_connected(&mut self) {
        until(&self.member, &mut self.events, |s| {
            s.connection == ConnectionState::Connected
        })
        .await;
    }

    /// What a host shows: the newest run, and whether it is up to date.
    fn shown(&self, around: Option<Id>) -> (Vec<String>, bool) {
        let state = self.member.state();
        let state = state.read();
        let segment = state.messages[&self.general].segment(around);
        (
            segment.messages.iter().map(|m| m.content.clone()).collect(),
            segment.latest,
        )
    }

    async fn until_shown(&mut self, contents: &[&str], latest: bool) {
        let general = self.general;
        until(&self.member, &mut self.events, |s| {
            s.messages.get(&general).is_some_and(|cache| {
                let segment = cache.segment(None);
                segment.latest == latest && segment.messages.iter().map(|m| &m.content).eq(contents)
            })
        })
        .await;
    }

    async fn until_requests(&self, count: usize) {
        timeout(WAIT, async {
            while self.https.log.lock().len() < count {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("requests: {:?}", self.https.log.lock()));
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[tokio::test]
async fn a_failed_catch_up_leaves_a_gap_that_can_be_filled() {
    let mut away = Away::new().await;
    let before = away.member.state().read().messages[&away.general].ordered()[0]
        .id
        .clone();
    let before = Id::try_from(&before[..]).unwrap();
    away.https.log.lock().clear();
    // Only the catch-up request fails: it has no cursor.
    *away.https.down.lock() = Some(|path| !path.contains("after=") && !path.contains("before="));
    away.miss(&["missed 1", "missed 2"]).await;
    away.until_connected().await;
    away.until_requests(1).await;
    assert_eq!(
        away.shown(None),
        (vec!["before".to_owned()], false),
        "the channel counts as up to date although its catch-up failed"
    );
    let _ = away
        .owner
        .send_message(post(away.general, "live"))
        .await
        .unwrap();
    // The new message does not join the run from before the outage.
    away.until_shown(&["live"], true).await;
    assert_eq!(
        away.shown(Some(before)),
        (vec!["before".to_owned()], false),
        "the gap is hidden"
    );
    // A host fills the gap from the message above it.
    let loaded = away.member.load_newer(away.general, before).await.unwrap();
    assert_eq!(
        loaded.iter().map(|m| &m.content).collect::<Vec<_>>(),
        ["missed 1", "missed 2", "live"]
    );
    let all = ["before", "missed 1", "missed 2", "live"].map(str::to_owned);
    assert_eq!(away.shown(None), (all.to_vec(), true));
    assert_eq!(away.shown(Some(before)), (all.to_vec(), true));
}

#[tokio::test]
async fn a_failed_catch_up_is_retried_from_the_displayed_channel() {
    let mut away = Away::new().await;
    // A second channel with cached messages. Its id is newer, so only being
    // displayed puts it first.
    let shown = away
        .owner
        .create_channel(v1::CreateChannel {
            name: "shown".into(),
            kind: v1::ChannelKind::Text.into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let _ = away.owner.send_message(post(shown, "hello")).await.unwrap();
    until(&away.member, &mut away.events, |s| {
        s.messages.contains_key(&shown)
    })
    .await;
    away.member.state().retain_loaded_messages(away.general);
    away.member.state().retain_loaded_messages(shown);
    let mut notices = away.member.subscribe();
    away.https.log.lock().clear();
    *away.https.down.lock() = Some(|_| true);
    away.miss(&["missed"]).await;
    away.until_connected().await;
    // Two rounds over both channels.
    away.until_requests(4).await;
    let _ = away
        .owner
        .send_message(post(away.general, "live"))
        .await
        .unwrap();
    *away.https.down.lock() = None;
    away.until_shown(&["before", "missed", "live"], true).await;
    let log = away.https.log.lock().clone();
    let status: Vec<_> = log.iter().map(|(_, status, _)| *status).collect();
    assert_eq!(status, [503, 503, 503, 503, 200, 200]);
    // The displayed channel is asked for first in every round.
    for round in log.chunks(2) {
        assert!(round[0].2.contains(&shown.to_string()), "{log:?}");
    }
    let waited = [log[2].0 - log[1].0, log[4].0 - log[3].0];
    assert!(waited[0] >= Duration::from_secs(2), "{waited:?}");
    assert!(waited[1] >= Duration::from_secs(4), "{waited:?}");
    let mut deferred = 0;
    loop {
        match notices.try_recv() {
            Ok(ClientEvent::Notice(text)) => deferred += usize::from(text.contains("deferred")),
            Ok(_) => {}
            Err(broadcast::error::TryRecvError::Empty) => break,
            Err(error) => panic!("{error}"),
        }
    }
    assert_eq!(deferred, 1, "one notice for one failed catch-up");
}

#[tokio::test]
async fn a_disconnect_during_a_retry_catches_up_after_the_next_resume() {
    let mut away = Away::new().await;
    away.https.log.lock().clear();
    *away.https.down.lock() = Some(|_| true);
    away.miss(&["missed 1"]).await;
    away.until_connected().await;
    away.until_requests(1).await;
    // Gone again while the retry waits.
    let dropped = Instant::now();
    away.miss(&["missed 2"]).await;
    *away.https.down.lock() = None;
    away.until_shown(&["before", "missed 1", "missed 2"], true)
        .await;
    let log = away.https.log.lock().clone();
    assert_eq!(log.len(), 2, "the first connection's retry ran on: {log:?}");
    assert!(log[1].0 - dropped >= Duration::from_secs(2), "{log:?}");
}

#[derive(Clone, Copy, Debug)]
enum End {
    Closed,
    SignedOut,
    Kicked,
    Hidden,
}

#[tokio::test]
async fn retries_end_with_the_session_and_with_access_to_the_channel() {
    tokio::join!(
        retries_end(End::Closed),
        retries_end(End::SignedOut),
        retries_end(End::Kicked),
        retries_end(End::Hidden),
    );
}

async fn retries_end(end: End) {
    let mut away = Away::new().await;
    away.https.log.lock().clear();
    *away.https.down.lock() = Some(|_| true);
    away.miss(&["missed"]).await;
    away.until_connected().await;
    // A second request shows that retries were running.
    away.until_requests(2).await;
    match end {
        // What `close` and dropping the client do, without giving it up.
        End::Closed => away.member.abort(),
        End::SignedOut => away.member.logout().await.unwrap(),
        End::Kicked => {
            let user_id = wire(own_id(&away.member));
            away.owner
                .kick_user(v1::KickUser {
                    user_id,
                    ..Default::default()
                })
                .await
                .unwrap();
        }
        End::Hidden => {
            away.owner
                .set_channel_override(v1::SetChannelOverride {
                    expected: None,
                    channel_id: wire(away.general),
                    role_id: wire(db::EVERYONE_ROLE_ID),
                    allow: 0,
                    deny: Permissions::VIEW_CHANNEL.bits(),
                })
                .await
                .unwrap();
        }
    }
    let general = away.general;
    if matches!(end, End::Kicked | End::Hidden) {
        until(&away.member, &mut away.events, |s| {
            !s.channels.contains_key(&general)
        })
        .await;
    }
    let ended = away.https.log.lock().len();
    // The pause after the second failure is at most five seconds.
    tokio::time::sleep(Duration::from_secs(6)).await;
    let log = away.https.log.lock().clone();
    assert_eq!(log.len(), ended, "{end:?}: retried anyway: {log:?}");
}
