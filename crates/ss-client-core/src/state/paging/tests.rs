use super::*;
use ss_proto::validate::id_to_bytes as wire;

fn member(user: Id) -> v1::Member {
    v1::Member {
        user: Some(v1::User {
            id: wire(user),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn welcome(account: Id) -> v1::Welcome {
    let own = member(account);
    v1::Welcome {
        user: own.user.clone(),
        snapshot: Some(v1::Snapshot {
            members: vec![own],
            ..Default::default()
        }),
        paging: Some(v1::WelcomePaging {
            generation: wire(Id::generate()),
            member_cursor: wire(Id::generate()),
            track_cursor: None,
        }),
        ..Default::default()
    }
}

#[test]
fn switching_accounts_reconnecting_and_removal_discard_outstanding_pages() {
    let store = StateStore::default();
    let a = Id::generate();
    let b = Id::generate();
    let mut pages = store.welcome(&welcome(a)).unwrap().unwrap();
    let old = v1::WelcomePage {
        generation: pages.generation.clone(),
        members: vec![member(Id::generate())],
        ..Default::default()
    };
    for account in [b, a] {
        let mut fresh = store.welcome(&welcome(account)).unwrap().unwrap();
        let before = store.read().views.cursor();
        for context in [&mut pages, &mut fresh] {
            assert!(matches!(
                store.welcome_page(context, old.clone()),
                Err(Error::StateChanged)
            ));
        }
        assert_eq!(store.read().views.cursor(), before);
        assert_eq!(
            store.read().members.keys().copied().collect::<Vec<_>>(),
            [account]
        );
    }
    let mut active = store.welcome(&welcome(b)).unwrap().unwrap();
    let page = v1::WelcomePage {
        generation: active.generation.clone(),
        ..old
    };
    store.removed();
    assert!(matches!(
        store.welcome_page(&mut active, page),
        Err(Error::StateChanged)
    ));
    assert_eq!(store.read().members.len(), 0);
}

#[test]
fn a_malformed_row_does_not_partially_commit_and_live_profiles_and_role_deletions_win() {
    let (actor, other, role) = (Id::generate(), Id::generate(), Id::generate());
    let mut w = welcome(Id::generate());
    let grant = v1::Role {
        id: wire(role),
        ..Default::default()
    };
    w.snapshot.as_mut().unwrap().roles.push(grant.clone());
    let store = StateStore::default();
    let mut pages = store.welcome(&w).unwrap().unwrap();
    let mut edited = member(actor);
    edited.user.as_mut().unwrap().display_name = "after sign-in".into();
    store
        .apply(Msg::MemberUpdated(v1::MemberUpdated {
            member: Some(edited.clone()),
        }))
        .unwrap();
    store
        .apply(Msg::RoleDeleted(v1::RoleDeleted { role: Some(grant) }))
        .unwrap();
    let mut previous = member(other);
    previous.roles.push(wire(role));
    let mut page = v1::WelcomePage {
        generation: pages.generation.clone(),
        members: vec![member(actor), previous, v1::Member::default()],
        ..Default::default()
    };
    let before = store.read().views.cursor();
    assert!(store.welcome_page(&mut pages, page.clone()).is_err());
    assert_eq!(store.read().views.cursor(), before);
    assert!(!store.read().members.contains_key(&other));
    page.members.pop();
    store.welcome_page(&mut pages, page).unwrap();
    let state = store.read();
    assert_eq!(&state.members[&actor], &edited);
    assert_eq!(state.members[&other].roles, Vec::<Bytes>::new());
    assert!(pages.complete());
}

#[test]
fn video_requires_current_visibility_and_a_matching_seat_even_after_a_room_returns() {
    let (account, room, conn) = (Id::generate(), Id::generate(), Id::generate());
    let channel = v1::Channel {
        id: wire(room),
        kind: v1::ChannelKind::Voice.into(),
        effective_permissions: Some(Permissions::VIEW_CHANNEL.bits()),
        ..Default::default()
    };
    let track = v1::Track {
        track_id: 12,
        kind: v1::TrackKind::Screen.into(),
        conn_id: wire(conn),
        user_id: wire(account),
        channel_id: wire(room),
        ..Default::default()
    };
    let mut w = welcome(account);
    w.paging.as_mut().unwrap().track_cursor = Some(wire(Id::generate()));
    let snapshot = w.snapshot.as_mut().unwrap();
    snapshot.channels.push(channel.clone());
    snapshot.voice_states.push(v1::VoiceState {
        user_id: wire(account),
        conn_id: wire(conn),
        channel_id: Some(wire(room)),
        ..Default::default()
    });
    let store = StateStore::default();
    let mut pages = store.welcome(&w).unwrap().unwrap();
    assert!(pages.visible(&store.read(), &track));
    let mut wrong_seat = track.clone();
    wrong_seat.conn_id = wire(Id::generate());
    assert!(!pages.visible(&store.read(), &wrong_seat));
    for rights in [None, Some(0)] {
        store
            .apply(Msg::ChannelUpdated(v1::ChannelUpdated {
                channel: Some(v1::Channel {
                    effective_permissions: rights,
                    ..channel.clone()
                }),
            }))
            .unwrap();
        assert!(!pages.visible(&store.read(), &track));
    }
    let revoke = Msg::ChannelDeleted(v1::ChannelDeleted {
        channel: Some(channel.clone()),
    });
    pages.observe(&revoke).unwrap();
    store.apply(revoke).unwrap();
    store
        .apply(Msg::ChannelCreated(v1::ChannelCreated {
            channel: Some(channel),
        }))
        .unwrap();
    store
        .apply(Msg::VoiceStateUpdated(v1::VoiceStateUpdated {
            conn_id: wire(conn),
            user_id: wire(account),
            channel_id: Some(wire(room)),
            ..Default::default()
        }))
        .unwrap();
    let late = v1::WelcomePage {
        generation: pages.generation.clone(),
        tracks: vec![track],
        ..Default::default()
    };
    let before = store.read().views.cursor();
    assert!(store.welcome_page(&mut pages, late).unwrap().is_none());
    assert_eq!(store.read().views.cursor(), before);
    assert_eq!(store.read().tracks.len(), 0);
}
