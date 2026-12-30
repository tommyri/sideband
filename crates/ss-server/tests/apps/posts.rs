//! The one message an app gets in chat when a round is done.

use serde_json::{Value, json};
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ChannelKind, ErrorCode, client_envelope::Msg, server_envelope::Msg as Event},
    validate::{id_from_bytes, id_to_bytes},
};

use super::{
    DAY, Device, NOON, TODAY, TOMORROW, World, code, dive, installing, krillion, remove_app,
};

const SAYS: &str = "Today’s dive is open";

fn posting() -> Value {
    let mut rules = krillion();
    rules["post"] = json!({ "says": SAYS, "about": "dives" });
    rules
}

impl World {
    async fn install_in(&self, rules: &Value, channel: Id) -> Id {
        self.server
            .install_app(self.owner.id, installing::file(rules), None, Some(channel))
            .await
            .unwrap()
    }
}

impl Device {
    async fn channel(&mut self, name: &str, kind: ChannelKind) -> Id {
        let made = self
            .command(Msg::CreateChannel(v1::CreateChannel {
                kind: kind.into(),
                name: name.into(),
                ..Default::default()
            }))
            .await;
        let Event::Ack(v1::Ack {
            result: Some(v1::ack::Result::ChannelId(channel)),
            ..
        }) = made
        else {
            panic!("expected a channel, got {made:?}");
        };
        id_from_bytes(&channel).unwrap()
    }

    fn posts(&self) -> Vec<v1::Message> {
        let made = self.heard.iter().filter_map(|event| match event {
            Event::MessageCreated(made) => made.message.clone(),
            _ => None,
        });
        made.collect()
    }

    /// The rounds of the posts, once there are `count`.
    async fn rounds(&mut self, count: usize) -> Vec<String> {
        while self.posts().len() < count {
            self.receive().await;
        }
        let posts = self.posts().into_iter();
        posts.map(|post| post.app_post.unwrap().round).collect()
    }

    async fn settings_of(&mut self, app: Id) -> v1::AppSettings {
        self.watch_apps().await;
        let apps = &self.apps.last().unwrap().apps;
        let app = apps.iter().find(|one| one.id == id_to_bytes(app)).unwrap();
        app.settings.clone().unwrap()
    }

    async fn post_in(&mut self, app: Id, channel: Option<Id>) -> Result<(), v1::Error> {
        let revision = self.settings_of(app).await.revision;
        self.manage(Msg::SetAppAccess(v1::SetAppAccess {
            app_id: id_to_bytes(app),
            revision,
            everyone: true,
            role_ids: Vec::new(),
            post_channel_id: channel.map(id_to_bytes),
        }))
        .await
    }

    async fn dives(&mut self, app: Id, round: &str) {
        self.add(app, Some(round), "dives", &dive(300))
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn it_comes_once_when_everyone_is_in_or_the_round_has_closed() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let general = alex.channel("general", ChannelKind::Text).await;
    let app = world.install_in(&posting(), general).await;
    assert_eq!(
        alex.settings_of(app).await.post_channel_id,
        Some(id_to_bytes(general))
    );
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;

    // On the first day nobody knows who usually takes part.
    mina.dives(app, TODAY).await;
    owen.dives(app, TODAY).await;
    world.set_time(NOON + DAY);
    mina.dives(app, TOMORROW).await;
    assert_eq!(alex.rounds(1).await, [TODAY]);
    let post = alex.posts().remove(0);
    assert_eq!(post.channel_id, id_to_bytes(general));
    assert_eq!(post.content, SAYS);
    assert_eq!(post.webhook_name.as_deref(), Some("Daily"));
    assert!(post.author.is_none() && post.mentions.is_empty());
    assert_eq!(post.app_post.unwrap().app_id, id_to_bytes(app));

    // Now it is those two. Whoever comes later makes no other post.
    owen.dives(app, TOMORROW).await;
    assert_eq!(alex.rounds(2).await, [TODAY, TOMORROW]);
    alex.dives(app, TOMORROW).await;
    world.set_time(NOON + 2 * DAY);
    mina.dives(app, "2026-12-31").await;
    // One day without anyone gets no post, and neither do days long gone.
    world.set_time(NOON + 5 * DAY);
    mina.dives(app, "2027-01-03").await;
    world.set_time(NOON + 6 * DAY);
    mina.dives(app, "2027-01-04").await;
    let rounds = alex.rounds(3).await;
    assert_eq!(rounds, [TODAY, TOMORROW, "2027-01-03"]);
}

#[tokio::test]
async fn it_waits_for_the_close_when_it_would_tell_something() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let general = alex.channel("general", ChannelKind::Text).await;
    let mut silent = posting();
    silent["data"]["dives"]["shows"] = json!("count");
    let mut closed = posting();
    closed["data"]["dives"]["see"] = json!("closed");
    let apps = [
        world.install_in(&silent, general).await,
        world.install_in(&closed, general).await,
        world.install_in(&posting(), general).await,
    ];
    let mut mina = world.joins("mina").await;
    let mut owen = world.joins("owen").await;
    for day in [TODAY, TOMORROW] {
        for app in apps {
            mina.dives(app, day).await;
            owen.dives(app, day).await;
        }
        if day == TODAY {
            world.set_time(NOON + DAY);
        }
    }
    // All of them for the day before, and only the last one for today.
    alex.rounds(4).await;
    let today: Vec<_> = alex
        .posts()
        .into_iter()
        .filter_map(|post| post.app_post.filter(|post| post.round == TOMORROW))
        .map(|post| id_from_bytes(&post.app_id).unwrap())
        .collect();
    assert_eq!(today, [apps[2]]);
}

#[tokio::test]
async fn whoever_manages_it_chooses_where() {
    let world = World::new().await;
    let mut alex = world.sign_in(&world.owner).await;
    let general = alex.channel("general", ChannelKind::Text).await;
    let room = alex.channel("room", ChannelKind::Voice).await;
    let app = world.install(&posting()).await;
    let quiet = world.install(&krillion()).await;
    assert_eq!(alex.settings_of(app).await.post_channel_id, None);
    let answer = alex.post_in(quiet, Some(general)).await;
    assert_eq!(code(answer), ErrorCode::Invalid);
    let answer = alex.post_in(app, Some(room)).await;
    assert_eq!(code(answer), ErrorCode::Invalid);
    let answer = alex.post_in(app, Some(Id::generate())).await;
    assert_eq!(code(answer), ErrorCode::NotFound);

    // What closed before someone chose a channel is over.
    let mut mina = world.joins("mina").await;
    let _role = world
        .role(&mut alex, mina.me, Permissions::MANAGE_APPS)
        .await;
    mina.dives(app, TODAY).await;
    world.set_time(NOON + DAY);
    mina.post_in(app, Some(general)).await.unwrap();
    assert_eq!(
        alex.settings_of(app).await.post_channel_id,
        Some(id_to_bytes(general))
    );
    mina.dives(app, TOMORROW).await;

    // So is what closed while the app was away.
    alex.manage(remove_app(app)).await.unwrap();
    world.set_time(NOON + 2 * DAY);
    let app_id = id_to_bytes(app);
    alex.manage(Msg::RestoreApp(v1::RestoreApp { app_id }))
        .await
        .unwrap();
    mina.dives(app, "2026-12-31").await;
    world.set_time(NOON + 3 * DAY);
    mina.dives(app, "2027-01-01").await;
    assert_eq!(alex.rounds(1).await, ["2026-12-31"]);

    // Without its channel it posts nowhere.
    let channel_id = id_to_bytes(general);
    alex.manage(Msg::DeleteChannel(v1::DeleteChannel { channel_id }))
        .await
        .unwrap();
    assert_eq!(alex.settings_of(app).await.post_channel_id, None);
    alex.post_in(app, None).await.unwrap();
}
