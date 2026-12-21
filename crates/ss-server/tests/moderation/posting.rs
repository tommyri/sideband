//! Exercise the control stream directly, including commands unavailable in the UI.
use bytes::Bytes;
use ss_proto::v1::{ErrorCode, ack};

use super::{
    Event, Id, Msg, Permissions, World, audit_log, command, common, error_code, hello, id_to_bytes,
    invite, join, login_hello, register_owner, until_event, user_id, v1, voice_named,
};

struct Session {
    _connection: ss_net::Connection,
    stream: common::Stream,
    id: Id,
    token: String,
    request: u32,
    general: Bytes,
    voice: Bytes,
}

impl Session {
    async fn sign_in(world: &World, login: v1::Hello) -> Self {
        let (connection, mut stream) = world.connect().await;
        let welcome = hello(&mut stream, login).await;
        let snapshot = welcome.snapshot.as_ref().unwrap();
        Self {
            _connection: connection,
            stream,
            id: user_id(&welcome),
            token: welcome.resume_token,
            request: 1,
            general: snapshot
                .channels
                .iter()
                .find(|c| c.name == "general")
                .unwrap()
                .id
                .clone(),
            voice: voice_named(snapshot, "General"),
        }
    }

    async fn owner(world: &World) -> Self {
        Self::sign_in(world, register_owner(world, "ada").await.1).await
    }

    async fn member(&self, world: &World, name: &str) -> Self {
        Self::sign_in(world, invite(world, self.id, name).await).await
    }

    async fn call(&mut self, msg: Msg) -> v1::ServerEnvelope {
        self.request += 1;
        command(&mut self.stream, self.request, msg).await
    }

    async fn ack(&mut self, msg: Msg) -> ack::Result {
        match self.call(msg).await.msg {
            Some(Event::Ack(ack)) => ack.result.unwrap(),
            other => panic!("expected Ack, got {other:?}"),
        }
    }

    async fn refused(&mut self, msg: Msg, expected: ErrorCode) {
        assert_eq!(error_code(&self.call(msg).await), i32::from(expected));
    }

    async fn restrictions(&mut self, who: Option<Id>, channel: Option<Bytes>) -> v1::PostingStatus {
        let ack::Result::PostingStatus(status) = self.ack(inspect(who, channel)).await else {
            panic!("expected posting status");
        };
        status
    }

    async fn assign(&mut self, who: Id, permissions: Permissions) -> Bytes {
        let ack::Result::Role(role) = self
            .ack(Msg::CreateRole(v1::CreateRole {
                name: format!("role-{}", permissions.bits()),
                permissions: permissions.bits(),
                position: 2,
                ..Default::default()
            }))
            .await
        else {
            panic!("expected role");
        };
        self.ack(Msg::SetUserRoles(v1::SetUserRoles {
            expected: None,
            user_id: id_to_bytes(who),
            role_ids: vec![role.id.clone()],
        }))
        .await;
        role.id
    }

    async fn audit(&self, world: &World) -> String {
        let response = super::audit_response(world, Some(&self.token)).await;
        assert_eq!(response.status(), super::StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }
}

fn restrict(user: Id, seconds: u32) -> Msg {
    Msg::SetMemberTimeout(v1::SetMemberTimeout {
        user_id: id_to_bytes(user),
        duration_seconds: seconds,
        reason: if seconds == 0 {
            String::new()
        } else {
            " Repeated posts ".into()
        },
    })
}

fn inspect(who: Option<Id>, channel_id: Option<Bytes>) -> Msg {
    Msg::GetPostingStatus(v1::GetPostingStatus {
        user_id: who.map(id_to_bytes),
        channel_id,
    })
}

fn slow(channel_id: &Bytes, seconds: u32) -> Msg {
    Msg::UpdateChannel(v1::UpdateChannel {
        channel_id: channel_id.clone(),
        slow_mode_seconds: Some(seconds),
        ..Default::default()
    })
}

fn post(channel: &Bytes, nonce: &str) -> Msg {
    Msg::SendMessage(v1::SendMessage {
        channel_id: channel.clone(),
        nonce: Some(nonce.into()),
        content: "hello".into(),
        ..Default::default()
    })
}

fn edit(message_id: Bytes) -> Msg {
    Msg::EditMessage(v1::EditMessage {
        message_id,
        content: "edited".into(),
        ..Default::default()
    })
}

#[tokio::test]
async fn timeouts_restrict_writes_across_sessions_but_preserve_voice_and_existing_dms() {
    let world = World::new().await;
    let mut owner = Session::owner(&world).await;
    let mut bea = owner.member(&world, "bea").await;
    let cyd = owner.member(&world, "cyd").await;
    let open = |user| {
        Msg::CreateDm(v1::CreateDm {
            user_ids: vec![id_to_bytes(user)],
        })
    };
    let ack::Result::DmChannel(dm) = bea.ack(open(owner.id)).await else {
        panic!()
    };
    let ack::Result::MessageId(original) = bea.ack(post(&bea.general, "first")).await else {
        panic!()
    };
    owner.ack(restrict(bea.id, 600)).await;
    let notified = |event: &Event| matches!(event, Event::MemberTimeoutChanged(change) if change.user_id == id_to_bytes(bea.id));
    assert!(until_event(&mut bea.stream, notified).await);
    let active = bea.restrictions(None, None).await;
    assert_eq!(active.reason, "Repeated posts");
    assert!(active.timeout_until.unwrap() > active.server_time);
    let mut other = Session::sign_in(&world, login_hello("bea")).await;
    assert_eq!(
        other.restrictions(None, None).await.timeout_until,
        active.timeout_until
    );
    other
        .refused(post(&bea.general, "second"), ErrorCode::Forbidden)
        .await;
    bea.refused(post(&bea.voice, "voice"), ErrorCode::Forbidden)
        .await;
    bea.refused(edit(original.clone()), ErrorCode::Forbidden)
        .await;
    bea.refused(
        Msg::AddReaction(v1::AddReaction {
            message_id: original,
            emoji: Some(v1::ReactionEmoji {
                kind: Some(v1::reaction_emoji::Kind::Unicode("👍".into())),
            }),
        }),
        ErrorCode::Forbidden,
    )
    .await;
    bea.refused(open(cyd.id), ErrorCode::Forbidden).await;
    bea.ack(open(owner.id)).await;
    let ack::Result::MessageId(private) = bea.ack(post(&dm.id, "dm")).await else {
        panic!()
    };
    bea.ack(edit(private)).await;
    bea.ack(join(&bea.voice)).await;
    owner.ack(restrict(bea.id, 0)).await;
    assert!(
        until_event(&mut bea.stream, |event| matches!(
            event,
            Event::MemberTimeoutChanged(_)
        ))
        .await
    );
    assert!(bea.restrictions(None, None).await.timeout_until.is_none());
    other.ack(post(&bea.general, "second")).await;
    let mut reader = world.pool.read().await.unwrap();
    let rows = audit_log::recent(&mut reader, 50).await.unwrap();
    for action in ["user.timeout", "user.timeout_lifted"] {
        let entry = rows.iter().find(|row| row.action == action).unwrap();
        assert_eq!(entry.actor_id, Some(owner.id));
        assert_eq!(entry.target_id, Some(bea.id));
        assert!(entry.details.contains("Repeated posts"));
    }
}

#[tokio::test]
async fn timeouts_require_a_higher_role_and_the_separate_permission_even_to_inspect() {
    let world = World::new().await;
    let mut owner = Session::owner(&world).await;
    let mut bea = owner.member(&world, "bea").await;
    let mut cyd = owner.member(&world, "cyd").await;
    owner
        .refused(restrict(owner.id, 60), ErrorCode::Forbidden)
        .await;
    owner
        .refused(restrict(cyd.id, 61), ErrorCode::Invalid)
        .await;
    owner.assign(bea.id, Permissions::MUTE_MEMBERS).await;
    bea.refused(restrict(cyd.id, 60), ErrorCode::Forbidden)
        .await;
    bea.refused(inspect(Some(cyd.id), None), ErrorCode::Forbidden)
        .await;
    let moderator = owner.assign(bea.id, Permissions::TIMEOUT_MEMBERS).await;
    bea.refused(restrict(owner.id, 60), ErrorCode::Forbidden)
        .await;
    bea.ack(restrict(cyd.id, 60)).await;
    assert_eq!(
        bea.restrictions(Some(cyd.id), None).await.reason,
        "Repeated posts"
    );
    bea.refused(
        inspect(Some(cyd.id), Some(cyd.general.clone())),
        ErrorCode::Forbidden,
    )
    .await;
    cyd.refused(restrict(cyd.id, 0), ErrorCode::Forbidden).await;
    bea.refused(restrict(cyd.id, 600), ErrorCode::Conflict)
        .await;
    sqlx::query("UPDATE member_timeouts SET expires_at = 1 WHERE user_id = ?")
        .bind(cyd.id)
        .execute(&mut *world.pool.write().await)
        .await
        .unwrap();
    let expired = cyd.restrictions(None, None).await;
    assert!(expired.timeout_until.is_none());
    assert_eq!(expired.reason, "");
    cyd.ack(post(&cyd.general, "back")).await;
    bea.refused(restrict(cyd.id, 0), ErrorCode::Conflict).await;
    owner
        .ack(Msg::SetUserRoles(v1::SetUserRoles {
            expected: None,
            user_id: id_to_bytes(cyd.id),
            role_ids: vec![moderator],
        }))
        .await;
    bea.refused(restrict(cyd.id, 60), ErrorCode::Forbidden)
        .await;
}

#[tokio::test]
async fn audit_readers_without_timeout_authority_receive_neither_reasons_nor_live_notices() {
    let world = World::new().await;
    let mut owner = Session::owner(&world).await;
    let bea = owner.member(&world, "bea").await;
    let mut observer = owner.member(&world, "cyd").await;
    owner.assign(observer.id, Permissions::VIEW_AUDIT_LOG).await;
    owner.ack(restrict(bea.id, 60)).await;
    owner.ack(restrict(bea.id, 0)).await;
    // Wait for a later event on this same stream, without relying on a sleep.
    owner.ack(post(&owner.general, "after")).await;
    assert!(
        until_event(&mut observer.stream, |event| {
            assert!(!matches!(event, Event::MemberTimeoutChanged(_)));
            matches!(event, Event::MessageCreated(_))
        })
        .await
    );
    assert!(owner.audit(&world).await.contains("Repeated posts"));
    let redacted = observer.audit(&world).await;
    assert!(redacted.contains("user.timeout_lifted"));
    assert!(!redacted.contains("Repeated posts"));
}

#[tokio::test]
async fn slow_mode_serializes_sends_per_member_and_room_without_penalizing_retries() {
    let world = World::new().await;
    let mut owner = Session::owner(&world).await;
    let mut bea = owner.member(&world, "bea").await;
    let mut other = Session::sign_in(&world, login_hello("bea")).await;
    let channel = bea.general.clone();
    bea.refused(slow(&channel, 30), ErrorCode::Forbidden).await;
    owner.refused(slow(&channel, 7), ErrorCode::Invalid).await;
    owner.ack(slow(&channel, 30)).await;
    // Delegated room management grants settings access in that room only.
    // It does not grant the Manage messages exemption.
    owner
        .ack(Msg::SetChannelAdmin(v1::SetChannelAdmin {
            channel_id: bea.voice.clone(),
            user_id: id_to_bytes(bea.id),
            appointed: true,
        }))
        .await;
    bea.ack(slow(&bea.voice, 60)).await;
    bea.refused(slow(&channel, 0), ErrorCode::Forbidden).await;
    let changed = |event: &Event| match event {
        Event::ChannelUpdated(update) => update
            .channel
            .as_ref()
            .is_some_and(|c| c.id == channel && c.slow_mode_seconds == 30),
        _ => false,
    };
    assert!(until_event(&mut other.stream, changed).await);
    let (first, second) = tokio::join!(
        bea.call(post(&channel, "a")),
        other.call(post(&channel, "b"))
    );
    let (success, failure, nonce) = if matches!(first.msg, Some(Event::Ack(_))) {
        (first, second, "a")
    } else {
        (second, first, "b")
    };
    let Some(Event::Ack(v1::Ack {
        result: Some(ack::Result::MessageId(id)),
        ..
    })) = success.msg
    else {
        panic!()
    };
    assert_eq!(error_code(&failure), i32::from(ErrorCode::RateLimited));
    let Some(Event::Error(error)) = failure.msg else {
        panic!()
    };
    assert!(
        error
            .retry_after_ms
            .is_some_and(|ms| (1..=30_000).contains(&ms))
    );
    assert_eq!(
        bea.ack(post(&channel, nonce)).await,
        ack::Result::MessageId(id.clone())
    );
    bea.ack(edit(id.clone())).await;
    bea.ack(Msg::DeleteMessage(v1::DeleteMessage { message_id: id }))
        .await;
    let status = bea.restrictions(None, Some(channel.clone())).await;
    assert!(status.slow_mode_until.unwrap() > status.server_time);
    bea.refused(post(&channel, "new"), ErrorCode::RateLimited)
        .await;
    bea.ack(post(&bea.voice, "v1")).await;
    bea.refused(post(&bea.voice, "v2"), ErrorCode::RateLimited)
        .await;
    owner.ack(restrict(bea.id, 60)).await;
    owner.ack(restrict(bea.id, 0)).await;
    bea.refused(post(&channel, "new"), ErrorCode::RateLimited)
        .await;
    owner.assign(bea.id, Permissions::MANAGE_MESSAGES).await;
    assert!(
        bea.restrictions(None, Some(channel.clone()))
            .await
            .slow_mode_until
            .is_none()
    );
    bea.ack(post(&channel, "new")).await;
    let mut reader = world.pool.read().await.unwrap();
    let rows = audit_log::recent(&mut reader, 50).await.unwrap();
    assert!(
        rows.iter()
            .any(|row| row.action == "channel.slow_mode" && row.details.contains("30"))
    );
}
