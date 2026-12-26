//! Changes to a group conversation reach its members in the order they were
//! saved, however long a command takes to be answered.

use super::*;

fn group_of(people: &[Id]) -> Msg {
    Msg::CreateDm(v1::CreateDm {
        user_ids: people.iter().map(|id| id_to_bytes(*id)).collect(),
    })
}

fn leave_group(group: &Bytes) -> Msg {
    Msg::LeaveDm(v1::LeaveDm {
        channel_id: group.clone(),
    })
}

fn rename(group: &Bytes, name: &str) -> Msg {
    Msg::UpdateChannel(v1::UpdateChannel {
        channel_id: group.clone(),
        name: Some(name.into()),
        ..Default::default()
    })
}

/// What `person` was told about `group` itself, oldest first.
fn news<'a>(person: &'a Person, group: &Bytes) -> Vec<(&'static str, &'a v1::Channel)> {
    person
        .seen
        .iter()
        .filter_map(|event| match event {
            Event::ChannelCreated(event) => Some(("created", event.channel.as_ref()?)),
            Event::ChannelUpdated(event) => Some(("updated", event.channel.as_ref()?)),
            Event::ChannelDeleted(event) => Some(("deleted", event.channel.as_ref()?)),
            _ => None,
        })
        .filter(|(_, channel)| channel.id == *group)
        .collect()
}

fn kinds(person: &Person, group: &Bytes) -> Vec<&'static str> {
    news(person, group)
        .into_iter()
        .map(|(kind, _)| kind)
        .collect()
}

/// Ada starts a group with Bea and Cyd, and everyone has heard of it.
async fn group(world: &World, cast: &mut Cast) -> Bytes {
    let created = cast
        .ada
        .command(group_of(&[cast.bea.user, cast.cyd.user]))
        .await;
    let Ok(Some(v1::ack::Result::DmChannel(channel))) = created else {
        panic!("no group: {created:?}");
    };
    world.settle(cast).await;
    for person in [&cast.ada, &cast.bea, &cast.cyd] {
        assert_eq!(kinds(person, &channel.id), ["created"]);
    }
    cast.forget();
    channel.id
}

/// Ada has left, but her command is not answered yet when Bea, the last one
/// there, leaves and so deletes the group.
#[tokio::test]
async fn a_group_the_last_two_leave_at_once_stays_gone() {
    let (world, mut cast) = World::new().await;
    let group = group(&world, &mut cast).await;
    cast.cyd.command(leave_group(&group)).await.unwrap();
    world.settle(&mut cast).await;
    cast.forget();

    let (reached, release) = world.server.effect_gate.arm();
    let request = cast.ada.send(leave_group(&group)).await;
    reached.await.unwrap();
    cast.bea.command(leave_group(&group)).await.unwrap();
    release.send(()).unwrap();
    cast.ada.reply(request).await.unwrap();

    world.settle(&mut cast).await;
    assert_eq!(kinds(&cast.ada, &group), ["deleted"]);
    assert_eq!(kinds(&cast.bea, &group), ["updated", "deleted"]);
    assert_eq!(kinds(&cast.cyd, &group), [""; 0]);
}

/// Everyone ends with the name that was saved last, the one who gave the
/// other name included.
#[tokio::test]
async fn the_last_name_of_a_group_wins_for_everyone() {
    let (world, mut cast) = World::new().await;
    let group = group(&world, &mut cast).await;

    let (reached, release) = world.server.effect_gate.arm();
    let request = cast.ada.send(rename(&group, "first")).await;
    reached.await.unwrap();
    cast.bea.command(rename(&group, "second")).await.unwrap();
    release.send(()).unwrap();
    cast.ada.reply(request).await.unwrap();

    world.settle(&mut cast).await;
    for person in [&cast.ada, &cast.bea, &cast.cyd] {
        let names: Vec<_> = news(person, &group)
            .into_iter()
            .map(|(_, channel)| channel.name.as_str())
            .collect();
        assert_eq!(names, ["first", "second"]);
    }
}

/// The reply to a command comes before its event, and the event before
/// anything that follows from the next command.
#[tokio::test]
async fn a_new_group_is_shown_once_and_before_its_first_message() {
    let (world, mut cast) = World::new().await;
    for _ in 0..3 {
        let people = [cast.bea.user, cast.cyd.user];
        let created = cast.ada.command(group_of(&people)).await;
        let Ok(Some(v1::ack::Result::DmChannel(channel))) = created else {
            panic!("no group: {created:?}");
        };
        assert_eq!(kinds(&cast.ada, &channel.id), [""; 0]);
        cast.ada.command(say(&channel.id)).await.unwrap();
        world.settle(&mut cast).await;
        for person in [&cast.ada, &cast.bea, &cast.cyd] {
            assert_eq!(kinds(person, &channel.id), ["created"]);
            person.position(is_message);
        }
        cast.forget();
    }
}
