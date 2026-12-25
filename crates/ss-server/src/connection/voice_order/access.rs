//! A member who is given access to a voice room is shown who is in it, along
//! with the room, whatever those people do at that moment. A member without
//! access is told nothing.

use ss_core::Permissions;

use super::*;

/// `stage` is open to one role only. Ada sees it as administrator and Bea has
/// the role; Cyd does not.
struct Closed {
    world: World,
    cast: Cast,
    crew: Bytes,
}

impl Closed {
    async fn new() -> Self {
        let (world, mut cast) = World::new().await;
        let open = Permissions::VIEW_CHANNEL
            | Permissions::CONNECT
            | Permissions::SPEAK
            | Permissions::STREAM;
        cast.ada
            .command(Msg::CreateRole(v1::CreateRole {
                name: "crew".into(),
                position: 1,
                ..Default::default()
            }))
            .await
            .unwrap();
        world.settle(&mut cast).await;
        let created = cast.ada.seen.iter().find_map(|event| match event {
            Event::RoleCreated(created) => created.role.clone(),
            _ => None,
        });
        let crew = created.unwrap().id;
        let everyone = cast.ada.welcome.roles.iter().find(|role| role.is_default);
        let everyone = everyone.unwrap().id.clone();
        for (role_id, allow, deny) in [
            (crew.clone(), open, Permissions::empty()),
            (everyone, Permissions::empty(), Permissions::VIEW_CHANNEL),
        ] {
            cast.ada
                .command(Msg::SetChannelOverride(v1::SetChannelOverride {
                    channel_id: cast.stage.clone(),
                    role_id,
                    allow: allow.bits(),
                    deny: deny.bits(),
                    expected: None,
                }))
                .await
                .unwrap();
        }
        let mut closed = Self { world, cast, crew };
        let grant = closed.roles(closed.cast.bea.user, true);
        closed.cast.ada.command(grant).await.unwrap();
        // Cyd's session drops the room, and Bea's has it.
        let stage = closed.cast.stage.clone();
        closed.cast.cyd.until(|event| deleted(event, &stage)).await;
        closed.cast.bea.command(join(&stage)).await.unwrap();
        closed.settle().await;
        closed
    }

    fn roles(&self, user: Id, crew: bool) -> Msg {
        Msg::SetUserRoles(v1::SetUserRoles {
            user_id: id_to_bytes(user),
            role_ids: crew.then(|| self.crew.clone()).into_iter().collect(),
            expected: None,
        })
    }

    /// Gives Cyd access to `stage`, or takes it, and reads what follows.
    async fn admit(&mut self, crew: bool) {
        let command = self.roles(self.cast.cyd.user, crew);
        self.cast.ada.command(command).await.unwrap();
        let stage = self.cast.stage.clone();
        self.cast
            .cyd
            .until(|event| {
                if crew {
                    shown(event, &stage)
                } else {
                    deleted(event, &stage)
                }
            })
            .await;
    }

    async fn settle(&mut self) {
        self.world.settle(&mut self.cast).await;
        self.cast.forget();
    }
}

fn shown(event: &Event, room: &Bytes) -> bool {
    matches!(event, Event::ChannelCreated(created)
        if created.channel.as_ref().unwrap().id == room)
}

fn deleted(event: &Event, room: &Bytes) -> bool {
    matches!(event, Event::ChannelDeleted(deleted)
        if deleted.channel.as_ref().unwrap().id == room)
}

fn share() -> Msg {
    Msg::StartStream(v1::StartStream {
        kind: v1::TrackKind::Screen.into(),
        codec: Some(v1::Codec {
            name: "avc1.64001f".into(),
            ..Default::default()
        }),
        ..Default::default()
    })
}

fn mute_self() -> Msg {
    Msg::SetVoiceState(v1::SetVoiceState {
        self_mute: true,
        self_deaf: false,
    })
}

/// The seats and tracks `person` was told of, as they were announced.
fn voice_news(person: &Person) -> Vec<&Event> {
    let voice =
        |event: &&Event| matches!(event, Event::VoiceStateUpdated(_) | Event::TrackAdded(_));
    person.seen.iter().filter(voice).collect()
}

#[tokio::test]
async fn a_room_is_shown_with_the_people_and_screens_in_it() {
    let mut closed = Closed::new().await;
    let bea = closed.cast.bea.user;
    closed.cast.bea.command(mute_self()).await.unwrap();
    closed.cast.bea.command(share()).await.unwrap();
    closed.cast.ada.command(mute(bea, true)).await.unwrap();
    closed
        .cast
        .ada
        .command(join(&closed.cast.stage))
        .await
        .unwrap();
    closed.settle().await;

    closed.admit(true).await;
    closed.world.settle(&mut closed.cast).await;
    let cyd = &closed.cast.cyd;
    let picture = cyd.picture();
    assert_eq!(picture.seats.len(), 2);
    assert_eq!(picture.tracks.len(), 3, "two voices and a screen");
    let state = cyd.seen.iter().find_map(|event| match event {
        Event::VoiceStateUpdated(state) if state.conn_id == closed.cast.bea.conn => Some(state),
        _ => None,
    });
    assert!(state.is_some_and(|state| state.self_mute && state.server_mute));
}

#[tokio::test]
async fn a_room_given_back_shows_who_is_in_it_now() {
    let mut closed = Closed::new().await;
    closed.admit(true).await;
    closed.settle().await;
    closed.admit(false).await;
    closed.settle().await;
    closed.cast.bea.command(leave()).await.unwrap();
    closed
        .cast
        .ada
        .command(join(&closed.cast.stage))
        .await
        .unwrap();
    closed.cast.ada.command(share()).await.unwrap();
    closed.settle().await;

    closed.admit(true).await;
    closed.world.settle(&mut closed.cast).await;
    let seats = closed.cast.cyd.picture().seats;
    assert_eq!(seats.keys().collect::<Vec<_>>(), [&closed.cast.ada.conn]);
}

/// Access can come back before the session noticed it was gone. The room then
/// never leaves the client, which must still hear of who entered meanwhile.
#[tokio::test]
async fn an_arrival_missed_while_access_was_briefly_gone_is_told_after_it() {
    let mut closed = Closed::new().await;
    closed.cast.bea.command(leave()).await.unwrap();
    closed.admit(true).await;
    closed.settle().await;
    let mut phone = closed.world.sign_in("ada", "").await;
    let (reached, release) = closed.world.server.effect_gate.arm();
    let take = closed.roles(closed.cast.cyd.user, false);
    let taking = closed.cast.ada.send(take).await;
    reached.await.unwrap();
    let stage = closed.cast.stage.clone();
    closed.cast.bea.command(join(&stage)).await.unwrap();
    closed.cast.bea.command(share()).await.unwrap();
    let mark = closed.world.mark();
    closed.cast.cyd.read_to(&mark).await;
    assert_eq!(voice_news(&closed.cast.cyd), Vec::<&Event>::new());

    let give = closed.roles(closed.cast.cyd.user, true);
    phone.command(give).await.unwrap();
    // The first thing in the room since then.
    closed.cast.bea.command(mute_self()).await.unwrap();
    closed.world.settle(&mut closed.cast).await;
    assert_eq!(closed.cast.cyd.picture().tracks.len(), 2);
    release.send(()).unwrap();
    closed.cast.ada.reply(taking).await.unwrap();
    closed.world.settle(&mut closed.cast).await;
}

/// What Bea does while the room is being shown: a name for it, where they sit
/// before, their commands, the rooms Cyd is then told they are in, and how
/// many tracks.
type Case = (&'static str, Bytes, Vec<Msg>, Vec<Option<Bytes>>, usize);

/// What people do between the room and the list of who is in it is in that
/// list, and does not follow it as news.
#[tokio::test]
async fn what_happens_while_a_room_is_being_shown_is_told_once() {
    let mut closed = Closed::new().await;
    let (general, stage) = (closed.cast.general.clone(), closed.cast.stage.clone());
    let bea = closed.cast.bea.user;
    let cases: [Case; 7] = [
        ("leaves", stage.clone(), vec![leave()], vec![], 0),
        (
            "moves out",
            stage.clone(),
            vec![join(&general)],
            vec![Some(general.clone())],
            1,
        ),
        (
            "moves in",
            general.clone(),
            vec![join(&stage)],
            vec![Some(stage.clone())],
            1,
        ),
        (
            "leaves and returns",
            stage.clone(),
            vec![leave(), join(&stage)],
            vec![Some(stage.clone())],
            1,
        ),
        (
            "visits",
            general.clone(),
            vec![join(&stage), join(&general)],
            vec![None, Some(general.clone())],
            1,
        ),
        (
            "mutes",
            stage.clone(),
            vec![mute_self()],
            vec![Some(stage.clone())],
            1,
        ),
        (
            "shares and stops",
            stage.clone(),
            vec![share(), Msg::StopStream(v1::StopStream {}), share()],
            vec![Some(stage.clone())],
            2,
        ),
    ];
    for (what, from, actions, told, tracks) in cases {
        closed.cast.bea.command(join(&from)).await.unwrap();
        closed.settle().await;
        let (reached, release) = closed.world.server.room_gate.arm();
        let give = closed.roles(closed.cast.cyd.user, true);
        closed.cast.ada.command(give).await.unwrap();
        reached.await.unwrap();
        for action in actions {
            closed.cast.bea.command(action).await.unwrap();
        }
        release.send(()).unwrap();
        closed.cast.cyd.until(|event| shown(event, &stage)).await;
        closed.world.settle(&mut closed.cast).await;
        let cyd = &closed.cast.cyd;
        assert_eq!(cyd.rooms(&closed.cast.bea.conn), told, "{what}");
        let added = |event: &&Event| matches!(event, Event::TrackAdded(_));
        assert_eq!(cyd.seen.iter().filter(added).count(), tracks, "{what}");
        closed.admit(false).await;
        closed.settle().await;
    }

    // A moderator's mute, too.
    closed.cast.bea.command(join(&stage)).await.unwrap();
    closed.settle().await;
    let (reached, release) = closed.world.server.room_gate.arm();
    let give = closed.roles(closed.cast.cyd.user, true);
    closed.cast.ada.command(give).await.unwrap();
    reached.await.unwrap();
    closed.cast.ada.command(mute(bea, true)).await.unwrap();
    release.send(()).unwrap();
    closed.cast.cyd.until(|event| shown(event, &stage)).await;
    closed.world.settle(&mut closed.cast).await;
    assert_eq!(closed.cast.cyd.rooms(&closed.cast.bea.conn), [Some(stage)]);
}

/// What happens after the list still arrives.
#[tokio::test]
async fn later_news_from_a_room_that_was_just_shown_arrives() {
    let mut closed = Closed::new().await;
    closed.admit(true).await;
    closed.settle().await;
    closed.cast.bea.command(share()).await.unwrap();
    closed.settle().await;
    closed.cast.bea.command(leave()).await.unwrap();
    closed.world.settle(&mut closed.cast).await;
    assert_eq!(closed.cast.cyd.rooms(&closed.cast.bea.conn), [None]);
}

#[tokio::test]
async fn a_member_without_access_is_told_nothing_of_a_room() {
    let mut closed = Closed::new().await;
    let stage = closed.cast.stage.clone();
    let quiet = |closed: &Closed| {
        assert_eq!(voice_news(&closed.cast.cyd), Vec::<&Event>::new());
    };
    closed.cast.bea.command(share()).await.unwrap();
    closed.cast.bea.command(leave()).await.unwrap();
    closed.cast.bea.command(join(&stage)).await.unwrap();
    closed.world.settle(&mut closed.cast).await;
    quiet(&closed);

    // Nor of the people they saw there while they had access.
    closed.admit(true).await;
    closed.settle().await;
    closed.admit(false).await;
    closed.settle().await;
    closed.cast.bea.command(leave()).await.unwrap();
    closed.world.settle(&mut closed.cast).await;
    quiet(&closed);
}

/// Clients rejoin the room they were last told they are in.
#[tokio::test]
async fn a_member_who_loses_the_room_they_are_in_is_told_they_left() {
    let mut closed = Closed::new().await;
    closed.admit(true).await;
    closed
        .cast
        .cyd
        .command(join(&closed.cast.stage))
        .await
        .unwrap();
    closed.settle().await;
    closed.admit(false).await;
    closed.world.settle(&mut closed.cast).await;
    let cyd = &closed.cast.cyd;
    assert_eq!(cyd.rooms(&cyd.conn), [None]);
}

/// Access goes, and the seat with it, after the member's own join and before
/// they were told of their seat.
#[tokio::test]
async fn a_member_hears_of_losing_a_seat_they_were_not_told_of() {
    let mut closed = Closed::new().await;
    closed.admit(true).await;
    closed.settle().await;
    let (reached, release) = closed.world.server.reply_gate.arm();
    let joining = closed.cast.cyd.send(join(&closed.cast.stage)).await;
    reached.await.unwrap();
    let take = closed.roles(closed.cast.cyd.user, false);
    closed.cast.ada.command(take).await.unwrap();
    release.send(()).unwrap();
    closed.cast.cyd.reply(joining).await.unwrap();
    let stage = closed.cast.stage.clone();
    closed.cast.cyd.until(|event| deleted(event, &stage)).await;
    closed.world.settle(&mut closed.cast).await;
    let cyd = &closed.cast.cyd;
    assert_eq!(cyd.rooms(&cyd.conn), [None]);
}

/// Access can go again between the room and the people in it.
#[tokio::test]
async fn nobody_is_shown_once_access_is_gone_again() {
    let mut closed = Closed::new().await;
    let (reached, release) = closed.world.server.room_gate.arm();
    let give = closed.roles(closed.cast.cyd.user, true);
    closed.cast.ada.command(give).await.unwrap();
    reached.await.unwrap();
    let take = closed.roles(closed.cast.cyd.user, false);
    closed.cast.ada.command(take).await.unwrap();
    release.send(()).unwrap();
    let stage = closed.cast.stage.clone();
    closed.cast.cyd.until(|event| deleted(event, &stage)).await;
    closed.world.settle(&mut closed.cast).await;
    assert_eq!(voice_news(&closed.cast.cyd), Vec::<&Event>::new());
    closed.admit(true).await;
    closed.world.settle(&mut closed.cast).await;
    assert_eq!(closed.cast.cyd.picture().seats.len(), 1);
}

/// Signs Cyd in on another device. `before` runs between the list of
/// channels in the `Welcome` and the list of who is in voice.
async fn sign_in_during(world: &World, before: impl Future<Output = ()>) -> Person {
    let (reached, release) = world.server.snapshot_gate.arm();
    let mut signing_in = Box::pin(world.sign_in("cyd", ""));
    tokio::select! {
        reached = reached => reached.unwrap(),
        _ = &mut signing_in => panic!("signed in past the gate"),
    }
    before.await;
    release.send(()).unwrap();
    signing_in.await
}

/// The `Welcome` lists the room and not the people in it, and access is back
/// before the session could take the room away.
#[tokio::test]
async fn signing_in_while_access_is_briefly_gone_still_shows_who_is_there() {
    let mut closed = Closed::new().await;
    closed.admit(true).await;
    closed.settle().await;
    let user = closed.cast.cyd.user;
    let (take, give) = (closed.roles(user, false), closed.roles(user, true));
    let mut phone = closed.world.sign_in("ada", "").await;
    let (reached, release) = closed.world.server.effect_gate.arm();
    let ada = &mut closed.cast.ada;
    let mut taking = 0;
    let mut late = sign_in_during(&closed.world, async {
        taking = ada.send(take).await;
        reached.await.unwrap();
    })
    .await;
    assert_eq!(late.picture(), Picture::default());
    phone.command(give).await.unwrap();
    let there = closed.cast.bea.conn.clone();
    late.until(|event| matches!(event, Event::VoiceStateUpdated(state) if state.conn_id == there))
        .await;
    closed.world.agree(&mut [&mut late]).await;
    release.send(()).unwrap();
    closed.cast.ada.reply(taking).await.unwrap();
    closed.world.agree(&mut [&mut late]).await;
}

/// The other way round: the `Welcome` says nothing of people in a room it
/// does not list.
#[tokio::test]
async fn signing_in_while_access_comes_shows_the_room_first() {
    let mut closed = Closed::new().await;
    let give = closed.roles(closed.cast.cyd.user, true);
    let ada = &mut closed.cast.ada;
    let mut late = sign_in_during(&closed.world, async {
        ada.command(give).await.unwrap();
    })
    .await;
    assert_eq!(late.picture(), Picture::default());
    let stage = closed.cast.stage.clone();
    late.until(|event| shown(event, &stage)).await;
    closed.world.agree(&mut [&mut late]).await;
    assert_eq!(late.picture().seats.len(), 1);
}

/// Access comes and goes at full speed while people move about.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_picture_is_right_after_access_and_people_change_at_once() {
    let mut closed = Closed::new().await;
    let (general, stage) = (closed.cast.general.clone(), closed.cast.stage.clone());
    for last in [true, false] {
        let commands: Vec<_> = (0..12)
            .map(|round| closed.roles(closed.cast.cyd.user, (round % 2 == 1) == last))
            .collect();
        let cast = &mut closed.cast;
        let access = async {
            for command in commands {
                cast.ada.command(command).await.unwrap();
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        };
        let wander = async {
            for _ in 0..12 {
                cast.bea.command(join(&stage)).await.unwrap();
                cast.bea.command(share()).await.unwrap();
                cast.bea.command(leave()).await.unwrap();
                cast.bea.command(join(&general)).await.unwrap();
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::join!(access, wander);
        // Someone entering the room flushes a pending diff.
        closed.cast.ada.command(join(&stage)).await.unwrap();
        closed.settle().await;
        closed.cast.ada.command(leave()).await.unwrap();
        closed.settle().await;
    }
}

/// Bot event streams follow the same rules.
#[tokio::test]
async fn a_bot_stream_is_shown_who_is_in_a_room() {
    let mut closed = Closed::new().await;
    let (_, _, token) = create_account(
        &closed.world.pool,
        None,
        "herald",
        "",
        Permissions::VIEW_CHANNEL,
    )
    .await
    .unwrap();
    let bot = closed.world.server.bot_caller(&token).await.unwrap();
    let user = bot.user.id;
    let mut stream = closed
        .world
        .server
        .bot_events(bot, super::super::bots::StreamFilter::default())
        .await
        .unwrap_or_else(|_| panic!("stream refused"));
    let mut next = async || {
        let frame = timeout(DEADLINE, stream.recv()).await.unwrap().unwrap();
        frame.msg.unwrap()
    };
    assert!(matches!(next().await, Event::Welcome(_)));

    let (reached, release) = closed.world.server.room_gate.arm();
    let give = closed.roles(user, true);
    closed.cast.ada.command(give).await.unwrap();
    reached.await.unwrap();
    closed.cast.bea.command(mute_self()).await.unwrap();
    release.send(()).unwrap();
    let room = closed.cast.stage.clone();
    while !shown(&next().await, &room) {}
    assert!(matches!(next().await, Event::TrackAdded(_)));
    let state = next().await;
    assert!(
        matches!(&state, Event::VoiceStateUpdated(state)
            if state.conn_id == closed.cast.bea.conn && state.self_mute),
        "{state:?}"
    );
    // Its later leave is the next thing about it.
    closed.cast.bea.command(leave()).await.unwrap();
    assert!(matches!(next().await, Event::TrackRemoved(_)));
    let left = next().await;
    assert!(
        matches!(&left, Event::VoiceStateUpdated(state) if state.channel_id.is_none()),
        "{left:?}"
    );
}
