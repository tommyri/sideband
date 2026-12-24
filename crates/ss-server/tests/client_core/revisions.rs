//! Which messages a member hears were edited or deleted. Search results are
//! kept or removed by it, so loaded history must never look like an edit.

use super::{
    Client, ClientEvent, Id, WAIT, World, broadcast, https, named, post, timeout, v1, wire,
};

/// Events until one that satisfies `last`, which is included.
async fn heard(
    events: &mut broadcast::Receiver<ClientEvent>,
    last: impl Fn(&ClientEvent) -> bool,
) -> Vec<ClientEvent> {
    let mut heard = Vec::new();
    timeout(WAIT, async {
        loop {
            let event = events.recv().await.unwrap();
            let done = last(&event);
            heard.push(event);
            if done {
                break;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("heard {heard:?}"));
    heard
}

fn revised(events: &[ClientEvent]) -> Vec<Id> {
    events
        .iter()
        .filter_map(|event| match event {
            ClientEvent::MessageRevised { message } => Some(*message),
            _ => None,
        })
        .collect()
}

async fn edit(client: &Client, message: Id, content: &str) {
    client
        .edit_message(v1::EditMessage {
            emoji_bindings: None,
            message_id: wire(message),
            content: content.into(),
            ..Default::default()
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn only_live_edits_and_deletions_are_revisions() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let mut sent = Vec::new();
    for text in ["one", "two", "three"] {
        sent.push(owner.send_message(post(general, text)).await.unwrap());
    }
    edit(&owner, sent[0], "one, edited before").await;

    // A member who has none of these messages loaded opens a match.
    let guest = world.guest(&owner).await;
    let mut events = guest.subscribe();
    let page = guest.load_around(general, sent[1]).await.unwrap();
    assert_eq!(page.len(), 3);
    let loaded = heard(
        &mut events,
        |event| matches!(event, ClientEvent::MessagesChanged { channel } if *channel == general),
    )
    .await;
    assert_eq!(revised(&loaded), []);

    // Neither a reaction to a loaded message nor a new message is a revision.
    owner
        .add_reaction(v1::AddReaction {
            message_id: wire(sent[1]),
            emoji: Some(v1::ReactionEmoji {
                kind: Some(v1::reaction_emoji::Kind::Unicode("👍".into())),
            }),
        })
        .await
        .unwrap();
    let _ = owner.send_message(post(general, "four")).await.unwrap();
    edit(&owner, sent[1], "two, edited").await;
    owner
        .delete_message(v1::DeleteMessage {
            message_id: wire(sent[2]),
        })
        .await
        .unwrap();
    let changes = heard(
        &mut events,
        |event| matches!(event, ClientEvent::MessageRevised { message } if *message == sent[2]),
    )
    .await;
    assert_eq!(revised(&changes), [sent[1], sent[2]]);
    task.abort();
}
