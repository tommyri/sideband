//! Random and exhaustive framing round-trips for both envelopes.
//!
//! `encode` then `decode`, and the same bytes through `read_frame`.

use bytes::Bytes;
use proptest::prelude::*;
use ss_proto::{
    decode, encode, read_frame,
    v1::{
        Ack, AddDmMembers, Attachment, BanUser, Banned, CardPart, Channel, ChannelCreated,
        ChannelDeleted, ChannelUpdated, ClientEnvelope, Codec, CreateChannel, CreateDm,
        CreateInvite, CreateRole, DeleteChannel, DeleteMessage, DeleteRole, EditMessage, Error,
        Hello, Invite, InviteCreated, InviteRevoked, JoinVoice, KickUser, Kicked, LeaveDm,
        LeaveVoice, LinkPreview, MarkRead, Member, MemberJoined, MemberLeft, MemberRolesUpdated,
        MemberUpdated, Message, MessageCreated, MessageDeleted, MessageUpdated, MoveChannel,
        MoveUser, Ping, Pong, Presence, PresenceUpdated, ReadState, ReadStateUpdated, RevokeInvite,
        Role, RoleCreated, RoleDeleted, RoleUpdated, SendMessage, ServerEnvelope, ServerInfo,
        ServerMuteUser, ServerNotice, SetChannelOverride, SetPreferredQuality, SetPresence,
        SetUserRoles, SetVoiceState, Snapshot, SubscribeTrack, Track, TrackAdded, TrackRemoved,
        Typing, TypingStarted, UnbanUser, UnsubscribeTrack, UpdateChannel, UpdateProfile,
        UpdateRole, User, VoiceSettings, VoiceState, VoiceStateUpdated, Welcome, ack,
        client_envelope, hello, server_envelope,
    },
};

#[derive(Clone, Debug)]
struct Sample {
    pick: u32,
    extra: u32,
    bits: u64,
    flag: bool,
    text: String,
    text2: String,
    blob: Bytes,
    blob2: Bytes,
    blobs: Vec<Bytes>,
    time: i64,
}

fn arb_bytes() -> impl Strategy<Value = Bytes> {
    proptest::collection::vec(any::<u8>(), 0..=16).prop_map(Bytes::from)
}

fn arb_string() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::char::range('a', 'z'), 0..=12)
        .prop_map(|chars| chars.into_iter().collect())
}

prop_compose! {
    fn arb_sample()(
        pick in any::<u32>(),
        extra in any::<u32>(),
        bits in any::<u64>(),
        flag in any::<bool>(),
        text in arb_string(),
        text2 in arb_string(),
        blob in arb_bytes(),
        blob2 in arb_bytes(),
        blobs in proptest::collection::vec(arb_bytes(), 0..=2),
        time in any::<i64>(),
    ) -> Sample {
        Sample {
            pick,
            extra,
            bits,
            flag,
            text,
            text2,
            blob,
            blob2,
            blobs,
            time,
        }
    }
}

fn code(n: u32, modulo: u32) -> i32 {
    i32::try_from(n % modulo).unwrap_or(0)
}

fn opt_blob(sample: &Sample) -> Option<Bytes> {
    sample.flag.then(|| sample.blob.clone())
}

fn user(sample: &Sample) -> User {
    User {
        deleted: false,
        id: sample.blob.clone(),
        username: sample.text.clone(),
        display_name: sample.text2.clone(),
        avatar_attachment_id: opt_blob(sample),
        kind: code(sample.pick, 3),
    }
}

fn voice(sample: &Sample) -> Option<VoiceSettings> {
    sample.flag.then(|| VoiceSettings {
        profile: code(sample.pick, 4),
        bitrate: sample.flag.then_some(sample.pick),
        user_limit: sample.flag.then_some(sample.extra),
    })
}

fn channel(sample: &Sample) -> Channel {
    Channel {
        invite_only: sample.flag,
        slow_mode_seconds: sample.extra,
        can_manage_room: true,
        effective_permissions: Some(ss_core::Permissions::EVERYONE.bits()),
        id: sample.blob.clone(),
        kind: code(sample.pick, 6),
        name: sample.text.clone(),
        topic: sample.flag.then(|| sample.text2.clone()),
        parent_id: opt_blob(sample),
        position: code(sample.extra, 10_000),
        voice: voice(sample),
        created_by: sample.flag.then(|| sample.blob2.clone()),
        created_at: sample.time,
        member_ids: sample.blobs.clone(),
        last_message_id: sample.flag.then(|| sample.blob.clone()),
    }
}

fn role(sample: &Sample) -> Role {
    Role {
        id: sample.blob.clone(),
        name: sample.text.clone(),
        color: sample.flag.then_some(sample.pick),
        permissions: sample.bits,
        position: code(sample.extra, 10_000),
        is_default: sample.flag,
    }
}

fn invite(sample: &Sample) -> Invite {
    Invite {
        id: sample.blob.clone(),
        code: sample.text.clone(),
        created_by: sample.blob2.clone(),
        max_uses: sample.flag.then_some(sample.pick),
        uses: sample.extra,
        expires_at: sample.flag.then_some(sample.time),
        created_at: sample.time,
        revoked_at: sample.flag.then_some(sample.time),
        install_revision: sample.flag.then(|| sample.text2.clone()),
    }
}

fn attachment(sample: &Sample) -> Attachment {
    Attachment {
        id: sample.blob.clone(),
        filename: sample.text.clone(),
        mime: sample.text2.clone(),
        size: sample.bits,
        width: sample.flag.then_some(sample.pick),
        height: sample.flag.then_some(sample.extra),
        state: code(sample.pick, 3),
    }
}

fn link_preview(sample: &Sample) -> LinkPreview {
    LinkPreview {
        url: sample.text.clone(),
        title: sample.flag.then(|| sample.text2.clone()),
        description: sample.flag.then(|| sample.text.clone()),
        image_url: sample.flag.then(|| sample.text2.clone()),
        site_name: sample.flag.then(|| sample.text.clone()),
        details: sample.flag.then(|| ss_proto::v1::LinkDetails {
            author: Some(sample.text.clone()),
            images: vec![sample.text2.clone()],
            ..Default::default()
        }),
    }
}

fn emoji_bindings(sample: &Sample) -> ss_proto::v1::EmojiBindings {
    ss_proto::v1::EmojiBindings {
        refs: vec![ss_proto::v1::EmojiRef {
            start_byte: sample.pick,
            byte_len: sample.extra,
            emoji_id: opt_blob(sample),
        }],
        base_edited_at: sample.time,
    }
}

fn card(sample: &Sample) -> Vec<CardPart> {
    let text = CardPart {
        text: Some(sample.text.clone()),
        r#as: sample.flag.then(|| sample.text2.clone()),
        fallback: sample.flag.then(|| sample.text.clone()),
        ..CardPart::default()
    };
    let button = CardPart {
        button: Some(sample.text.clone()),
        link: Some(sample.text2.clone()),
        ..CardPart::default()
    };
    let picture = CardPart {
        picture: Some(sample.text2.clone()),
        alt: Some(sample.text.clone()),
        ..CardPart::default()
    };
    let column = CardPart {
        column: vec![text.clone(), button],
        ..CardPart::default()
    };
    let row = CardPart {
        row: vec![picture, column],
        ..CardPart::default()
    };
    if sample.flag {
        vec![text, row]
    } else {
        Vec::new()
    }
}

fn topic(sample: &Sample) -> ss_proto::v1::Topic {
    ss_proto::v1::Topic {
        id: sample.blob2.clone(),
        name: sample.text.clone(),
    }
}

fn about(sample: &Sample) -> ss_proto::v1::AppEntryRef {
    ss_proto::v1::AppEntryRef {
        list: sample.text.clone(),
        entry_id: sample.blob2.clone(),
        row: Some(sample.pick),
    }
}

fn message(sample: &Sample) -> Message {
    Message {
        emoji_refs: emoji_bindings(sample).refs,
        gif_id: sample.flag.then(|| sample.text2.clone()),
        card: card(sample),
        id: sample.blob.clone(),
        channel_id: sample.blob2.clone(),
        author: sample.flag.then(|| user(sample)),
        content: sample.text.clone(),
        reply_to: opt_blob(sample),
        attachments: if sample.flag {
            vec![attachment(sample)]
        } else {
            Vec::new()
        },
        mentions: sample.blobs.clone(),
        link_previews: if sample.flag {
            vec![link_preview(sample)]
        } else {
            Vec::new()
        },
        created_at: sample.time,
        edited_at: sample.flag.then_some(sample.time),
        webhook_id: sample.flag.then(|| sample.blob2.clone()),
        webhook_name: sample.flag.then(|| sample.text.clone()),
        test: sample.flag,
        pinned: sample.flag,
        topic: sample.flag.then(|| topic(sample)),
        about: sample.flag.then(|| about(sample)),
        app_post: sample.flag.then(|| ss_proto::v1::AppPost {
            app_id: sample.blob.clone(),
            round: sample.text.clone(),
        }),
        group: sample.flag.then(|| ss_proto::v1::PostGroup {
            count: sample.pick,
            label: sample.text.clone(),
            lines: vec![sample.text2.clone()],
        }),
        reactions: if sample.flag {
            vec![ss_proto::v1::ReactionSummary {
                emoji: Some(ss_proto::v1::ReactionEmoji {
                    kind: Some(if sample.extra.is_multiple_of(2) {
                        ss_proto::v1::reaction_emoji::Kind::CustomId(ss_proto::v1::CustomReaction {
                            id: sample.blob.clone(),
                            name: sample.text2.clone(),
                            legacy: sample.pick.is_multiple_of(2),
                        })
                    } else {
                        ss_proto::v1::reaction_emoji::Kind::Unicode(sample.text2.clone())
                    }),
                }),
                count: sample.pick,
                me: sample.flag,
            }]
        } else {
            Vec::new()
        },
    }
}

fn member(sample: &Sample) -> Member {
    Member {
        user: Some(user(sample)),
        roles: sample.blobs.clone(),
        presence: Some(Presence {
            status: code(sample.pick, 5),
            activity: sample.text.clone(),
            game_since_ms: sample.flag.then_some(i64::from(sample.pick)),
        }),
    }
}

fn voice_state(sample: &Sample) -> VoiceState {
    VoiceState {
        user_id: sample.blob.clone(),
        conn_id: sample.blob2.clone(),
        channel_id: opt_blob(sample),
        self_mute: sample.flag,
        self_deaf: sample.pick.is_multiple_of(2),
        server_mute: sample.extra.is_multiple_of(2),
    }
}

fn codec(sample: &Sample) -> Codec {
    Codec {
        name: sample.text.clone(),
        sample_rate: sample.pick,
        channels: sample.extra,
        description: sample.blob.clone(),
    }
}

fn renditions(sample: &Sample) -> Vec<ss_proto::v1::Rendition> {
    if !sample.flag {
        return Vec::new();
    }
    (0..2)
        .map(|index| ss_proto::v1::Rendition {
            index,
            width: sample.pick,
            height: sample.extra,
            fps: sample.pick ^ index,
            bitrate: sample.bits,
            codec: (index == 1).then(|| codec(sample)),
        })
        .collect()
}

fn track(sample: &Sample) -> Track {
    Track {
        track_id: sample.pick,
        user_id: sample.blob.clone(),
        conn_id: sample.blob2.clone(),
        kind: code(sample.pick, 4),
        codec: Some(codec(sample)),
        channel_id: sample.blob.clone(),
        media_id: sample.pick,
        app_audio: sample.flag,
        renditions: renditions(sample),
    }
}

fn read_state(sample: &Sample) -> ReadState {
    ReadState {
        channel_id: sample.blob.clone(),
        last_read_message_id: sample.blob2.clone(),
        mention_count: sample.pick,
        unread_count: sample.pick.rotate_left(7),
    }
}

fn ack_result(sample: &Sample) -> Option<ack::Result> {
    match sample.pick % 14 {
        12 => Some(ack::Result::PostingStatus(ss_proto::v1::PostingStatus {
            timeout_until: sample.flag.then_some(sample.time),
            slow_mode_until: Some(sample.time),
            server_time: sample.time,
            reason: sample.text.clone(),
        })),
        11 => Some(ack::Result::ConnectionStats(
            ss_proto::v1::ConnectionStats {
                sent_packets: sample.bits,
                lost_packets: u64::from(sample.pick),
            },
        )),
        0 => None,
        1 => Some(ack::Result::Empty(ss_proto::v1::Empty {})),
        2 => Some(ack::Result::MessageId(sample.blob.clone())),
        3 => Some(ack::Result::ChannelId(sample.blob.clone())),
        4 => Some(ack::Result::Invite(invite(sample))),
        5 => Some(ack::Result::DmChannel(channel(sample))),
        6 => Some(ack::Result::Role(role(sample))),
        7 => Some(ack::Result::User(user(sample))),
        13 => Some(ack::Result::FollowedTopics(ss_proto::v1::FollowedTopics {
            topics: vec![ss_proto::v1::FollowedTopic {
                topic: Some(topic(sample)),
                channel_id: sample.blob.clone(),
                sender: sample.text.clone(),
            }],
        })),
        9 => Some(ack::Result::WelcomePage(ss_proto::v1::WelcomePage {
            generation: sample.blob.clone(),
            next: opt_blob(sample),
            members: vec![member(sample)],
            tracks: vec![track(sample)],
        })),
        10 => {
            let mut settings = reaction_settings(sample);
            settings
                .field_changes
                .push(ss_proto::v1::SettingsFieldChange {
                    field: "emojiPerMessage".into(),
                    actor_name: sample.text.clone(),
                    actor_username: sample.text2.clone(),
                    changed_at_ms: sample.time,
                });
            Some(ack::Result::ReactionLimits(settings))
        }
        _ => Some(ack::Result::Webhook(ss_proto::v1::Webhook {
            id: sample.blob.clone(),
            channel_id: sample.blob2.clone(),
            name: sample.text.clone(),
            token: sample.flag.then(|| sample.text2.clone()),
            created_by: sample.blob.clone(),
            created_at: sample.time,
        })),
    }
}

fn client_envelope(selector: u32, sample: &Sample) -> ClientEnvelope {
    ClientEnvelope {
        request_id: sample.pick,
        msg: client_msg(selector, sample),
    }
}

fn client_msg(selector: u32, sample: &Sample) -> Option<client_envelope::Msg> {
    let which = selector % 66;
    if which == 0 {
        return None;
    }
    let msg = if which == 65 {
        client_envelope::Msg::DeleteMember(ss_proto::v1::DeleteMember {
            user_id: sample.blob.clone(),
        })
    } else if which == 64 {
        client_envelope::Msg::RemoveMemberDevice(ss_proto::v1::RemoveMemberDevice {
            user_id: sample.blob.clone(),
            device_id: sample.blob.clone(),
        })
    } else if which == 63 {
        client_envelope::Msg::UnpinMessage(ss_proto::v1::UnpinMessage {
            message_id: sample.blob.clone(),
        })
    } else if which == 62 {
        client_envelope::Msg::PinMessage(ss_proto::v1::PinMessage {
            message_id: sample.blob.clone(),
        })
    } else if which <= 16 {
        client_msg_low(which, sample)
    } else {
        client_msg_high(which, sample)
    };
    Some(msg)
}

fn client_msg_low(which: u32, sample: &Sample) -> client_envelope::Msg {
    match which {
        1 => client_envelope::Msg::Hello(Hello {
            protocol_version: sample.pick,
            client_name: sample.text.clone(),
            client_version: sample.text2.clone(),
            os: sample.text.clone(),
            auth: hello_auth(sample),
            server_password: sample.text.clone(),
            paged_welcome: sample.flag,
        }),
        2 => client_envelope::Msg::Ping(Ping {
            sent_at: sample.time,
        }),
        3 => client_envelope::Msg::JoinVoice(JoinVoice {
            channel_id: sample.blob.clone(),
            self_mute: sample.flag,
            self_deaf: sample.pick.is_multiple_of(2),
        }),
        4 => client_envelope::Msg::LeaveVoice(LeaveVoice {}),
        5 => client_envelope::Msg::SetVoiceState(SetVoiceState {
            self_mute: sample.flag,
            self_deaf: sample.extra.is_multiple_of(2),
        }),
        6 => client_envelope::Msg::SendMessage(SendMessage {
            emoji_bindings: sample.flag.then(|| emoji_bindings(sample)),
            channel_id: sample.blob.clone(),
            content: sample.text.clone(),
            reply_to: opt_blob(sample),
            attachment_ids: sample.blobs.clone(),
            gif_id: sample.flag.then(|| sample.text2.clone()),
            card: card(sample),
            nonce: sample.flag.then(|| sample.text2.clone()),
            topic: sample.flag.then(|| ss_proto::v1::PostTopic {
                name: sample.text.clone(),
                id: Some(sample.text2.clone()),
            }),
            about: sample.flag.then(|| about(sample)),
        }),
        7 => client_envelope::Msg::EditMessage(EditMessage {
            emoji_bindings: sample.flag.then(|| emoji_bindings(sample)),
            message_id: sample.blob.clone(),
            content: sample.text.clone(),
            card: card(sample),
        }),
        8 => client_envelope::Msg::DeleteMessage(DeleteMessage {
            message_id: sample.blob.clone(),
        }),
        9 => client_envelope::Msg::Typing(Typing {
            channel_id: sample.blob.clone(),
        }),
        10 => client_envelope::Msg::MarkRead(MarkRead {
            channel_id: sample.blob.clone(),
            message_id: sample.blob2.clone(),
        }),
        11 => client_envelope::Msg::CreateDm(CreateDm {
            user_ids: sample.blobs.clone(),
        }),
        12 => client_envelope::Msg::CreateChannel(CreateChannel {
            kind: code(sample.pick, 6),
            name: sample.text.clone(),
            parent_id: opt_blob(sample),
            position: code(sample.extra, 10_000),
            topic: sample.flag.then(|| sample.text2.clone()),
            voice: voice(sample),
        }),
        13 => client_envelope::Msg::UpdateChannel(UpdateChannel {
            slow_mode_seconds: sample.flag.then_some(sample.extra),
            channel_id: sample.blob.clone(),
            kind: sample.flag.then_some(code(sample.pick, 6)),
            name: sample.flag.then(|| sample.text.clone()),
            parent_id: opt_blob(sample),
            position: sample.flag.then_some(code(sample.extra, 10_000)),
            topic: sample.flag.then(|| sample.text2.clone()),
            voice: voice(sample),
        }),
        14 => client_envelope::Msg::DeleteChannel(DeleteChannel {
            channel_id: sample.blob.clone(),
        }),
        15 => client_envelope::Msg::MoveChannel(MoveChannel {
            channel_id: sample.blob.clone(),
            parent_id: opt_blob(sample),
            position: code(sample.extra, 10_000),
        }),
        _ => client_envelope::Msg::CreateInvite(CreateInvite {
            max_uses: sample.flag.then_some(sample.pick),
            expires_at: sample.flag.then_some(sample.time),
        }),
    }
}

fn client_msg_high(which: u32, sample: &Sample) -> client_envelope::Msg {
    match which {
        17 => client_envelope::Msg::RevokeInvite(RevokeInvite {
            invite_id: sample.blob.clone(),
        }),
        18 => client_envelope::Msg::KickUser(KickUser {
            user_id: sample.blob.clone(),
            reason: sample.text.clone(),
        }),
        19 => client_envelope::Msg::BanUser(BanUser {
            user_id: sample.blob.clone(),
            reason: sample.text.clone(),
            expires_at: sample.flag.then_some(sample.time),
        }),
        20 => client_envelope::Msg::UnbanUser(UnbanUser {
            user_id: sample.blob.clone(),
        }),
        21 => client_envelope::Msg::MoveUser(MoveUser {
            user_id: sample.blob.clone(),
            channel_id: sample.blob2.clone(),
        }),
        22 => client_envelope::Msg::ServerMuteUser(ServerMuteUser {
            user_id: sample.blob.clone(),
            muted: sample.flag,
        }),
        23 => client_envelope::Msg::CreateRole(CreateRole {
            name: sample.text.clone(),
            color: sample.flag.then_some(sample.pick),
            permissions: sample.bits,
            position: code(sample.extra, 10_000),
        }),
        24 => client_envelope::Msg::UpdateRole(UpdateRole {
            expected: sample.flag.then(|| ss_proto::v1::ExpectedRoleFields {
                name: sample.text2.clone(),
                color: Some(sample.extra),
                permissions: sample.bits,
            }),
            role_id: sample.blob.clone(),
            name: sample.flag.then(|| sample.text.clone()),
            color: sample.flag.then_some(sample.pick),
            permissions: sample.flag.then_some(sample.bits),
            position: sample.flag.then_some(code(sample.extra, 10_000)),
            clear_color: sample.flag,
        }),
        25 => client_envelope::Msg::DeleteRole(DeleteRole {
            role_id: sample.blob.clone(),
        }),
        26 => client_envelope::Msg::SetUserRoles(SetUserRoles {
            expected: sample.flag.then(|| ss_proto::v1::ExpectedAssignments {
                role_ids: sample.blobs.clone(),
            }),
            user_id: sample.blob.clone(),
            role_ids: sample.blobs.clone(),
        }),
        27 => client_envelope::Msg::SetChannelOverride(SetChannelOverride {
            expected: sample.flag.then_some(ss_proto::v1::ExpectedOverride {
                allow: sample.bits,
                deny: u64::from(sample.pick),
            }),
            channel_id: sample.blob.clone(),
            role_id: sample.blob2.clone(),
            allow: sample.bits,
            deny: sample.bits ^ u64::from(sample.pick),
        }),
        28 => client_envelope::Msg::UpdateProfile(UpdateProfile {
            avatar_revision: 1,
            display_name: sample.text.clone(),
            avatar_attachment_id: opt_blob(sample),
        }),
        29 => client_envelope::Msg::SubscribeTrack(SubscribeTrack {
            tile: false,
            track_id: sample.pick,
            renditions: sample.flag,
            max_height: sample.extra,
            max_fps: sample.pick,
            prefer_full: sample.flag,
        }),
        30 => client_envelope::Msg::UnsubscribeTrack(UnsubscribeTrack {
            track_id: sample.pick,
        }),
        31 => client_envelope::Msg::RequestKeyframe(ss_proto::v1::RequestKeyframe {
            track_id: sample.pick,
            rendition: sample.extra,
        }),
        33 => client_envelope::Msg::SetPresence(SetPresence {
            status: code(sample.pick, 5),
            activity: sample.text.clone(),
            game_seconds: sample.flag.then_some(sample.pick),
        }),
        34 => client_envelope::Msg::LeaveDm(LeaveDm {
            channel_id: sample.blob.clone(),
        }),
        35 => client_envelope::Msg::AddDmMembers(AddDmMembers {
            channel_id: sample.blob.clone(),
            user_ids: sample.blobs.clone(),
        }),
        _ => client_msg_admin(which, sample),
    }
}

fn client_msg_admin(which: u32, sample: &Sample) -> client_envelope::Msg {
    match which {
        36 => client_envelope::Msg::CreateWebhook(ss_proto::v1::CreateWebhook {
            channel_id: sample.blob.clone(),
            name: sample.text.clone(),
        }),
        37 => client_envelope::Msg::DeleteWebhook(ss_proto::v1::DeleteWebhook {
            webhook_id: sample.blob.clone(),
        }),
        38 => client_envelope::Msg::MoveRole(ss_proto::v1::MoveRole {
            role_id: sample.blob.clone(),
            before_role_id: opt_blob(sample),
        }),
        39 => client_envelope::Msg::SetChannelAdmin(ss_proto::v1::SetChannelAdmin {
            channel_id: sample.blob.clone(),
            user_id: sample.blob2.clone(),
            appointed: sample.flag,
        }),
        40 => client_envelope::Msg::CreatePrivateChannel(ss_proto::v1::CreatePrivateChannel {
            room: Some(CreateChannel {
                name: sample.text.clone(),
                ..Default::default()
            }),
        }),
        41 => client_envelope::Msg::SetRoomInvitation(ss_proto::v1::SetRoomInvitation {
            channel_id: sample.blob.clone(),
            user_id: sample.blob2.clone(),
            invited: sample.flag,
        }),
        42 => client_envelope::Msg::ListEmoji(ss_proto::v1::ListEmoji {
            cursor: opt_blob(sample),
            limit: sample.pick,
        }),
        43 => client_envelope::Msg::DeleteEmoji(ss_proto::v1::DeleteEmoji {
            emoji_id: sample.blob.clone(),
        }),
        44 => client_envelope::Msg::SetEmojiLimits(ss_proto::v1::SetEmojiLimits {
            image_bytes: sample.flag.then_some(sample.bits),
            frames: sample.flag.then_some(sample.pick),
            emoji: Some(sample.extra),
            adds_per_10_minutes: None,
        }),
        46 => client_envelope::Msg::ListWelcomePage(ss_proto::v1::ListWelcomePage {
            generation: sample.blob.clone(),
            cursor: sample.blob2.clone(),
        }),
        47 => client_envelope::Msg::SetReactionLimits(ss_proto::v1::SetReactionLimits {
            emoji_per_message: Some(sample.pick),
            per_member: Some(sample.extra),
            expected_revision: sample.text.clone(),
        }),
        49 => client_envelope::Msg::SetMemberTimeout(ss_proto::v1::SetMemberTimeout {
            user_id: sample.blob.clone(),
            duration_seconds: sample.extra,
            reason: sample.text.clone(),
        }),
        51 => client_envelope::Msg::PauseStream(ss_proto::v1::PauseStream {
            track_id: sample.pick,
        }),
        52 => client_envelope::Msg::SetTopicFollowed(ss_proto::v1::SetTopicFollowed {
            topic_id: sample.blob.clone(),
            followed: sample.flag,
        }),
        53 => client_envelope::Msg::ListFollowedTopics(ss_proto::v1::ListFollowedTopics {}),
        54 => client_envelope::Msg::WatchApp(ss_proto::v1::WatchApp {
            app_id: sample.blob.clone(),
            watch_id: sample.pick,
            round: sample.flag.then(|| sample.text.clone()),
        }),
        55 => client_envelope::Msg::UnwatchApp(ss_proto::v1::UnwatchApp {
            watch_id: sample.pick,
        }),
        56 => client_envelope::Msg::ChangeApp(app_change(sample)),
        57 => client_envelope::Msg::WatchApps(ss_proto::v1::WatchApps {}),
        58 => client_envelope::Msg::SetAppAccess(app_access(sample)),
        59 => client_envelope::Msg::RemoveApp(ss_proto::v1::RemoveApp {
            app_id: sample.blob.clone(),
        }),
        60 => client_envelope::Msg::RestoreApp(ss_proto::v1::RestoreApp {
            app_id: sample.blob.clone(),
        }),
        61 => client_envelope::Msg::DeleteApp(ss_proto::v1::DeleteApp {
            app_id: sample.blob.clone(),
        }),
        50 => client_envelope::Msg::GetPostingStatus(ss_proto::v1::GetPostingStatus {
            user_id: opt_blob(sample),
            channel_id: opt_blob(sample),
        }),
        48 => client_envelope::Msg::GetConnectionStats(ss_proto::v1::GetConnectionStats {}),
        _ => client_envelope::Msg::SetPreferredQuality(SetPreferredQuality {
            tile: sample.flag,
            sample: Some(playback_sample(sample)),
            track_id: sample.pick,
            max_height: sample.extra,
            max_fps: sample.pick,
            prefer_full: sample.flag,
        }),
    }
}

fn app_access(sample: &Sample) -> ss_proto::v1::SetAppAccess {
    ss_proto::v1::SetAppAccess {
        app_id: sample.blob.clone(),
        revision: sample.pick,
        everyone: sample.flag,
        role_ids: vec![sample.blob2.clone()],
        post_channel_id: opt_blob(sample),
    }
}

fn app_change(sample: &Sample) -> ss_proto::v1::ChangeApp {
    use ss_proto::v1::{AppAdd, AppChange, AppEdit, AppRemove, app_change::Change};
    let (list, id) = (sample.text.clone(), sample.blob2.clone());
    let changes = [
        Change::Add(AppAdd {
            list: list.clone(),
            id: id.clone(),
            item: sample.text2.clone(),
        }),
        Change::Edit(AppEdit {
            list: list.clone(),
            id: id.clone(),
            to: sample.text2.clone(),
        }),
        Change::Remove(AppRemove { list, id }),
    ];
    ss_proto::v1::ChangeApp {
        app_id: sample.blob.clone(),
        round: sample.flag.then(|| sample.text.clone()),
        changes: changes
            .map(|change| AppChange {
                change: Some(change),
            })
            .into(),
    }
}

fn apps_updated(sample: &Sample) -> ss_proto::v1::AppsUpdated {
    use ss_proto::v1::{AppPlace, AppSettings, AppsUpdated, InstalledApp};
    AppsUpdated {
        apps: vec![InstalledApp {
            id: sample.blob.clone(),
            name: sample.text.clone(),
            version: sample.text2.clone(),
            author: sample.text.clone(),
            file_hash: sample.blob2.clone(),
            file_size: sample.pick,
            places: vec![AppPlace::Line.into(), AppPlace::Room.into()],
            can_use: sample.flag,
            installed_by: sample.blob.clone(),
            settings: sample.flag.then(|| AppSettings {
                revision: sample.extra,
                everyone: !sample.flag,
                role_ids: vec![sample.blob2.clone()],
                installed_at: i64::from(sample.pick),
                removed_at: sample.flag.then_some(0),
                deletes_at: Some(i64::from(sample.extra)),
                post_channel_id: sample.flag.then(|| sample.blob.clone()),
            }),
        }],
    }
}

fn app_update(sample: &Sample) -> ss_proto::v1::AppUpdate {
    use ss_proto::v1::{AppEntry, AppListFacts, AppListUpdate, AppMembers, AppRound, AppUpdate};
    let members = AppMembers {
        user_ids: vec![sample.blob.clone(), sample.blob2.clone()],
    };
    AppUpdate {
        watch_id: sample.pick,
        reset: sample.flag,
        more: !sample.flag,
        round: Some(AppRound {
            day: sample.text.clone(),
            opens: i64::from(sample.pick),
            closes: i64::from(sample.extra),
            open: sample.flag,
        }),
        manager: sample.flag.then_some(false),
        chat: sample.flag.then(|| ss_proto::v1::AppChat {
            channel: Some(channel(sample)),
            read_state: Some(read_state(sample)),
        }),
        lists: vec![AppListUpdate {
            name: sample.text2.clone(),
            entries: vec![AppEntry {
                id: sample.blob.clone(),
                by: sample.blob2.clone(),
                at: i64::from(sample.extra),
                changed: sample.flag.then_some(0),
                item: sample.text.clone(),
            }],
            removed: vec![sample.blob2.clone()],
            facts: Some(AppListFacts {
                count: sample.flag.then_some(sample.pick),
                who: Some(members.clone()),
                waiting: sample.flag.then_some(members),
            }),
        }],
    }
}

fn hello_auth(sample: &Sample) -> Option<hello::Auth> {
    match sample.pick % 5 {
        0 => None,
        1 => Some(hello::Auth::SessionToken(sample.text.clone())),
        2 => Some(hello::Auth::ResumeToken(sample.text2.clone())),
        3 => Some(hello::Auth::BotToken(sample.text2.clone())),
        _ => Some(hello::Auth::Profile(ss_proto::v1::ProfileAuth {
            membership_key: sample.blob.clone(),
            device_key: sample.blob2.clone(),
            device_signature: sample.blob.clone(),
            register: Some(ss_proto::v1::ProfileRegister {
                username: sample.text.clone(),
                invite_code: sample.text2.clone(),
                membership_signature: sample.blob2.clone(),
            }),
        })),
    }
}

fn server_envelope(selector: u32, sample: &Sample) -> ServerEnvelope {
    ServerEnvelope {
        request_id: sample.pick,
        msg: server_msg(selector, sample),
    }
}

fn server_msg(selector: u32, sample: &Sample) -> Option<server_envelope::Msg> {
    let which = selector % 42;
    if which == 0 {
        return None;
    }
    let msg = if which == 41 {
        server_envelope::Msg::MessageUnpinned(ss_proto::v1::MessageUnpinned {
            message_id: sample.blob.clone(),
            channel_id: sample.blob2.clone(),
        })
    } else if which == 40 {
        server_envelope::Msg::MessagePinned(ss_proto::v1::MessagePinned {
            message_id: sample.blob.clone(),
            channel_id: sample.blob2.clone(),
        })
    } else if which == 39 {
        server_envelope::Msg::AppsUpdated(apps_updated(sample))
    } else if which == 38 {
        server_envelope::Msg::AppWatchEnded(ss_proto::v1::AppWatchEnded {
            watch_id: sample.pick,
        })
    } else if which == 37 {
        server_envelope::Msg::AppUpdate(app_update(sample))
    } else if which == 36 {
        server_envelope::Msg::TopicFollowChanged(ss_proto::v1::TopicFollowChanged {
            topic_id: sample.blob.clone(),
            followed: sample.flag,
        })
    } else if which <= 14 {
        server_msg_low(which, sample)
    } else {
        server_msg_high(which, sample)
    };
    Some(msg)
}

fn server_msg_low(which: u32, sample: &Sample) -> server_envelope::Msg {
    match which {
        1 => server_envelope::Msg::Welcome(Welcome {
            user: Some(user(sample)),
            server_info: Some(ServerInfo {
                name: sample.text.clone(),
                version: sample.text2.clone(),
                has_public_icon: sample.flag,
                profile_sync: !sample.flag,
                features: if sample.flag {
                    vec![sample.text.clone()]
                } else {
                    Vec::new()
                },
            }),
            resume_token: sample.text.clone(),
            snapshot: Some(snapshot(sample)),
            conn_id: sample.blob.clone(),
            profile_grant_generation: sample.flag.then_some(u64::from(sample.extra)),
            paging: sample.flag.then(|| ss_proto::v1::WelcomePaging {
                generation: sample.blob.clone(),
                member_cursor: sample.blob.clone(),
                track_cursor: opt_blob(sample),
            }),
        }),
        2 => server_envelope::Msg::Ack(Ack {
            request_id: sample.pick,
            result: ack_result(sample),
        }),
        3 => server_envelope::Msg::Error(Error {
            request_id: sample.pick,
            code: code(sample.pick, 10),
            message: sample.text.clone(),
            min_version: sample.flag.then_some(sample.pick),
            max_version: sample.flag.then_some(sample.extra),
            retry_after_ms: sample.flag.then_some(sample.pick),
        }),
        4 => server_envelope::Msg::Pong(Pong {
            sent_at: sample.time,
            server_time: sample.time,
        }),
        5 => server_envelope::Msg::ChannelCreated(ChannelCreated {
            channel: Some(channel(sample)),
        }),
        6 => server_envelope::Msg::ChannelUpdated(ChannelUpdated {
            channel: Some(channel(sample)),
        }),
        7 => server_envelope::Msg::ChannelDeleted(ChannelDeleted {
            channel: Some(channel(sample)),
        }),
        8 => server_envelope::Msg::MemberJoined(MemberJoined {
            member: Some(member(sample)),
        }),
        9 => server_envelope::Msg::MemberLeft(MemberLeft {
            member: Some(member(sample)),
        }),
        10 => server_envelope::Msg::MemberUpdated(MemberUpdated {
            member: Some(member(sample)),
        }),
        11 => server_envelope::Msg::PresenceUpdated(PresenceUpdated {
            user_id: sample.blob.clone(),
            status: code(sample.pick, 5),
            activity: sample.text.clone(),
            game_since_ms: sample.flag.then_some(i64::from(sample.pick)),
        }),
        12 => server_envelope::Msg::VoiceStateUpdated(VoiceStateUpdated {
            user_id: sample.blob.clone(),
            conn_id: sample.blob2.clone(),
            channel_id: opt_blob(sample),
            self_mute: sample.flag,
            self_deaf: sample.pick.is_multiple_of(2),
            server_mute: sample.extra.is_multiple_of(2),
        }),
        13 => server_envelope::Msg::TrackAdded(TrackAdded {
            track_id: sample.pick,
            user_id: sample.blob.clone(),
            conn_id: sample.blob2.clone(),
            kind: code(sample.pick, 4),
            codec: Some(codec(sample)),
            channel_id: sample.blob.clone(),
            media_id: sample.pick,
            app_audio: sample.flag,
            renditions: renditions(sample),
        }),
        _ => server_envelope::Msg::TrackRemoved(TrackRemoved {
            track_id: sample.pick,
        }),
    }
}

fn message_created(sample: &Sample) -> MessageCreated {
    MessageCreated {
        message: Some(message(sample)),
        nonce: sample.flag.then(|| sample.text2.clone()),
        followed: sample.flag,
    }
}

fn server_msg_high(which: u32, sample: &Sample) -> server_envelope::Msg {
    match which {
        15 => server_envelope::Msg::MessageCreated(message_created(sample)),
        16 => server_envelope::Msg::MessageUpdated(MessageUpdated {
            message: Some(message(sample)),
            nonce: sample.flag.then(|| sample.text2.clone()),
        }),
        17 => server_envelope::Msg::MessageDeleted(MessageDeleted {
            message: Some(message(sample)),
            nonce: sample.flag.then(|| sample.text2.clone()),
        }),
        18 => server_envelope::Msg::TypingStarted(TypingStarted {
            channel_id: sample.blob.clone(),
            user_id: sample.blob2.clone(),
        }),
        19 => server_envelope::Msg::ReadStateUpdated(ReadStateUpdated {
            channel_id: sample.blob.clone(),
            last_read_message_id: sample.blob2.clone(),
            mention_count: sample.pick,
            unread_count: sample.pick.rotate_left(7),
        }),
        20 => server_envelope::Msg::RoleCreated(RoleCreated {
            role: Some(role(sample)),
        }),
        21 => server_envelope::Msg::RoleUpdated(RoleUpdated {
            role: Some(role(sample)),
        }),
        22 => server_envelope::Msg::RoleDeleted(RoleDeleted {
            role: Some(role(sample)),
        }),
        23 => server_envelope::Msg::MemberRolesUpdated(MemberRolesUpdated {
            user_id: sample.blob.clone(),
            role_ids: sample.blobs.clone(),
        }),
        24 => server_envelope::Msg::InviteCreated(InviteCreated {
            invite: Some(invite(sample)),
        }),
        25 => server_envelope::Msg::InviteRevoked(InviteRevoked {
            invite: Some(invite(sample)),
        }),
        26 => server_envelope::Msg::Kicked(Kicked {
            reason: sample.text.clone(),
            expires_at: sample.flag.then_some(sample.time),
        }),
        27 => server_envelope::Msg::Banned(Banned {
            reason: sample.text.clone(),
            expires_at: sample.flag.then_some(sample.time),
        }),
        28 => server_envelope::Msg::SubscriberStats(ss_proto::v1::SubscriberStats {
            media_id: sample.extra,
            revision: sample.bits,
            full_probes: sample.pick,
            track_id: sample.pick,
            renditions: (0..=u32::from(sample.flag))
                .map(|index| ss_proto::v1::RenditionStats {
                    index,
                    subscribers: sample.pick,
                    congested: sample.extra,
                    resets: sample.pick ^ sample.extra,
                    max_backlog_ms: sample.extra,
                    bytes: sample.bits,
                })
                .collect(),
        }),
        29 => server_envelope::Msg::EmojiCreated(ss_proto::v1::EmojiCreated {
            emoji: Some(custom_emoji(sample)),
            revision: sample.blob2.clone(),
            previous_revision: sample.blob.clone(),
        }),
        30 => server_envelope::Msg::EmojiDeleted(ss_proto::v1::EmojiDeleted {
            emoji: Some(custom_emoji(sample)),
            revision: sample.blob.clone(),
            previous_revision: sample.blob2.clone(),
        }),
        31 => server_envelope::Msg::EmojiLimitsChanged(ss_proto::v1::EmojiLimitsChanged {
            limits: Some(ss_proto::v1::EmojiLimits {
                image_bytes: u64::from(sample.pick),
                frames: sample.extra,
                emoji: sample.pick,
                adds_per_10_minutes: sample.extra,
            }),
            ceilings: None,
            revision: sample.blob2.clone(),
            previous_revision: sample.blob.clone(),
        }),
        32 => server_envelope::Msg::ServerSettingsChanged(ss_proto::v1::ServerSettingsChanged {
            name: sample.text.clone(),
            has_public_icon: sample.flag,
            profile_sync: !sample.flag,
            change: Some(settings_change(sample)),
        }),
        33 => server_envelope::Msg::ReactionLimitsChanged(ss_proto::v1::ReactionLimitsChanged {
            settings: Some(reaction_settings(sample)),
        }),
        34 => server_envelope::Msg::MemberTimeoutChanged(ss_proto::v1::MemberTimeoutChanged {
            user_id: sample.blob.clone(),
        }),
        _ => server_envelope::Msg::ServerNotice(ServerNotice {
            text: sample.text.clone(),
        }),
    }
}

fn reaction_settings(sample: &Sample) -> ss_proto::v1::ReactionSettings {
    ss_proto::v1::ReactionSettings {
        revision: sample.text.clone(),
        change: Some(settings_change(sample)),
        field_changes: vec![],
        limits: Some(ss_proto::v1::ReactionLimits {
            per_member: sample.pick,
            emoji_per_message: sample.extra,
        }),
        ceilings: None,
    }
}

fn settings_change(sample: &Sample) -> ss_proto::v1::SettingsChange {
    ss_proto::v1::SettingsChange {
        revision: sample.text.clone(),
        actor_name: sample.text2.clone(),
        changed_at_ms: i64::from(sample.pick),
    }
}

fn custom_emoji(sample: &Sample) -> ss_proto::v1::CustomEmoji {
    ss_proto::v1::CustomEmoji {
        id: sample.blob.clone(),
        name: sample.text.clone(),
        attachment_id: sample.blob2.clone(),
        created_by: sample.blob.clone(),
        created_at: sample.time,
        mime: sample.text2.clone(),
        size: sample.bits,
        width: sample.pick,
        height: sample.extra,
        animated: sample.flag,
    }
}

fn snapshot(sample: &Sample) -> Snapshot {
    let channels = if sample.flag {
        vec![channel(sample)]
    } else {
        Vec::new()
    };
    Snapshot {
        channels: channels.clone(),
        roles: if sample.flag {
            vec![role(sample)]
        } else {
            Vec::new()
        },
        members: if sample.flag {
            vec![member(sample)]
        } else {
            Vec::new()
        },
        voice_states: if sample.flag {
            vec![voice_state(sample)]
        } else {
            Vec::new()
        },
        tracks: if sample.flag {
            vec![track(sample)]
        } else {
            Vec::new()
        },
        read_states: if sample.flag {
            vec![read_state(sample)]
        } else {
            Vec::new()
        },
        direct_messages: channels,
        older_dm_unread: u32::from(sample.flag),
        direct_messages_next: sample.flag.then(|| sample.blob2.clone()),
        emoji_revision: sample.flag.then(|| sample.blob.clone()),
    }
}

fn fixed_sample(flag: bool) -> Sample {
    Sample {
        pick: 3,
        extra: 4,
        bits: 1 << 9,
        flag,
        text: "alpha".to_owned(),
        text2: "beta".to_owned(),
        blob: Bytes::from(vec![1; 16]),
        blob2: Bytes::from(vec![2; 4]),
        blobs: vec![Bytes::from(vec![3, 4]), Bytes::from_static(&[5])],
        time: 1_700_000_000_000,
    }
}

fn assert_sync_round_trip<M>(message: &M)
where
    M: prost::Message + Default + PartialEq + std::fmt::Debug,
{
    let frame = encode(message).expect("frame");
    let decoded: M = decode(frame.as_ref()).expect("decode");
    assert_eq!(&decoded, message);
}

async fn assert_async_round_trip<M>(message: &M)
where
    M: prost::Message + Default + PartialEq + std::fmt::Debug,
{
    let frame = encode(message).expect("frame");
    let (mut writer, mut reader) = tokio::io::duplex(frame.len() + 64);
    tokio::io::AsyncWriteExt::write_all(&mut writer, &frame)
        .await
        .expect("write");
    drop(writer);
    let got: M = read_frame(&mut reader).await.expect("read");
    assert_eq!(&got, message);
}

#[test]
fn every_variant_round_trips() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    for flag in [false, true] {
        let sample = fixed_sample(flag);
        for selector in 0..54 {
            let message = client_envelope(selector, &sample);
            assert_sync_round_trip(&message);
            runtime.block_on(assert_async_round_trip(&message));
        }
        for selector in 0..37 {
            let message = server_envelope(selector, &sample);
            assert_sync_round_trip(&message);
            runtime.block_on(assert_async_round_trip(&message));
        }
    }
}

#[test]
fn paging_is_additive_and_an_omitted_capability_stays_off() {
    use prost::Message as _;
    // A v2 Hello with no paging tag must keep its byte representation.
    let old = Hello::decode(&[8, 2][..]).unwrap();
    assert!(!old.paged_welcome);
    assert_eq!(old.encode_to_vec(), [8, 2]);
    let offered = Hello {
        paged_welcome: true,
        ..old
    };
    assert_eq!(offered.encode_to_vec(), [8, 2, 104, 1]);
    assert!(Welcome::decode(&[][..]).unwrap().paging.is_none());
    let sample = fixed_sample(true);
    let reply = ServerEnvelope::ack(
        7,
        ack::Result::WelcomePage(ss_proto::v1::WelcomePage {
            generation: sample.blob.clone(),
            members: vec![member(&sample)],
            tracks: vec![track(&sample)],
            next: Some(sample.blob2.clone()),
        }),
    );
    assert_sync_round_trip(&reply);
}

proptest! {
    #[test]
    fn random_envelopes_round_trip(
        selector in any::<u32>(),
        sample in arb_sample(),
    ) {
        let client = client_envelope(selector, &sample);
        let server = server_envelope(selector, &sample);
        let client_frame = encode(&client).unwrap();
        let server_frame = encode(&server).unwrap();
        let client_decoded: ClientEnvelope = decode(&client_frame).unwrap();
        let server_decoded: ServerEnvelope = decode(&server_frame).unwrap();
        prop_assert_eq!(client_decoded, client);
        prop_assert_eq!(server_decoded, server);
        prop_assert!(client_frame.len() <= ss_proto::MAX_FRAME_LEN + ss_proto::HEADER_LEN);
        prop_assert!(server_frame.len() <= ss_proto::MAX_FRAME_LEN + ss_proto::HEADER_LEN);
    }
}

fn playback_sample(sample: &Sample) -> ss_proto::v1::PlaybackSample {
    ss_proto::v1::PlaybackSample {
        media_id: sample.pick,
        sequence: sample.bits,
        received_bytes: sample.extra,
        visible: sample.flag,
        ..Default::default()
    }
}
