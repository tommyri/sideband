//! The `Welcome` measurements in `docs/security.md` section 7. The cost
//! examples here use synthetic presence, seats and cursors. The live tests
//! sign in over QUIC and compare the actual first reply with server metrics.
//!
//! In the cost examples, [`Strings::Longest`] uses long four-byte strings
//! where allowed, gives every member an avatar, and gives the members
//! that can be online at once (one per connection, `MAX_CONNECTIONS`) a full
//! presence activity. [`Strings::Typical`] uses short ASCII names, no topics,
//! no avatars and no activity. [`Topics`] says how the seeded channels carry
//! topics under [`Strings::Longest`].

mod common;
#[path = "welcome_bound/live.rs"]
mod live;

use std::sync::Arc;

use prost::Message as _;
use ss_core::{ChannelKind, Id, Permissions, UserKind, VoiceProfile};
use ss_proto::{v1, validate::id_to_bytes};
use ss_server::{
    MAX_CONNECTIONS, auth, connection,
    db::{self, NewChannel, NewRole, NewUser, channels, roles, users},
    limits,
    perms::PermissionService,
    snapshot,
};

/// Four UTF-8 bytes, a letter (not hidden, not changed by NFC).
const WIDE: char = '𝕏';

#[derive(Clone, Copy, PartialEq, Eq)]
enum Strings {
    Longest,
    Typical,
}

impl Strings {
    /// `chars` wide characters, or the typical text.
    fn text(self, chars: usize, typical: &str) -> String {
        match self {
            Self::Longest => std::iter::repeat_n(WIDE, chars).collect(),
            Self::Typical => typical.to_owned(),
        }
    }

    fn username(self, n: usize) -> String {
        match self {
            Self::Longest => format!("u{n:0>31}"),
            Self::Typical => format!("member{n}"),
        }
    }
}

/// Topics on the seeded channels. [`Strings::Typical`] channels have none.
#[derive(Clone, Copy)]
enum Topics {
    /// Every channel's topic at the 1,024-character limit.
    Full,
    /// No topic anywhere.
    Absent,
    /// This many topic bytes in all, spread as evenly as the four-byte
    /// characters allow over every channel but the category. Each topic adds
    /// a few bytes of framing, so the most topics is the largest `Welcome`
    /// for a given budget.
    Spread(usize),
}

impl Topics {
    /// Characters in the topic of the `n`th of `channels` channels.
    fn chars(self, n: usize, channels: usize) -> usize {
        match self {
            Self::Full => ss_server::text::MAX_TOPIC,
            Self::Absent => 0,
            Self::Spread(bytes) => {
                let total = bytes / WIDE.len_utf8();
                total / channels + usize::from(n < total % channels)
            }
        }
    }
}

/// The guild a measurement seeds.
#[derive(Clone, Copy)]
struct Guild {
    strings: Strings,
    members: usize,
    /// Roles besides User, Mod and Admin.
    roles: usize,
    /// Of those roles, how many each member holds.
    held: usize,
    /// Channels besides the one category they sit in.
    channels: usize,
    topics: Topics,
}

struct Seeded {
    viewer: Id,
    pool: Arc<db::Pool>,
    perms: PermissionService,
    dir: tempfile::TempDir,
}

async fn seed(guild: Guild) -> Seeded {
    let voices = if guild.strings == Strings::Longest {
        guild.channels
    } else {
        0
    };
    seed_rooms(guild, voices).await
}

async fn seed_rooms(guild: Guild, voices: usize) -> Seeded {
    let dir = tempfile::tempdir().unwrap();
    let pool = Arc::new(
        db::Pool::open(dir.path().join("sideband.db"))
            .await
            .unwrap(),
    );
    let strings = guild.strings;
    let mut guard = pool.write().await;
    let mut tx = sqlx::Connection::begin(&mut *guard).await.unwrap();
    let mut role_ids = Vec::with_capacity(guild.roles);
    for n in 0..guild.roles {
        let role = NewRole {
            id: Id::generate(),
            name: strings.text(100, "Moderators"),
            color: Some(0xFF_FF_FF),
            permissions: Permissions::all(),
            position: i64::try_from(n).unwrap() + 10,
        };
        role_ids.push(roles::insert(&mut tx, role).await.unwrap().id);
    }
    let mut viewer = None;
    for n in 0..guild.members.max(1) {
        let user = NewUser {
            id: Id::generate(),
            username: strings.username(n),
            display_name: strings.text(64, "Member Name"),
            kind: UserKind::User,
        };
        let user = users::insert(&mut tx, user).await.unwrap().id;
        viewer.get_or_insert(user);
        for role in role_ids.iter().take(guild.held) {
            roles::assign(&mut tx, user, *role).await.unwrap();
        }
    }
    let creator = viewer.unwrap();
    let category = channels::insert(
        &mut tx,
        channel(strings, creator, ChannelKind::Category, None, 1, 0),
    )
    .await
    .unwrap()
    .id;
    let mut topic_bytes = 0;
    for n in 0..guild.channels {
        let position = i64::try_from(n).unwrap() + 10;
        let chars = guild.topics.chars(n, guild.channels);
        let kind = if n < voices {
            ChannelKind::Voice
        } else {
            ChannelKind::Text
        };
        let row = channel(strings, creator, kind, Some(category), position, chars);
        topic_bytes += row.topic.as_ref().map_or(0, String::len);
        channels::insert(&mut tx, row).await.unwrap();
    }
    if let (Strings::Longest, Topics::Spread(bytes)) = (strings, guild.topics) {
        assert_eq!(topic_bytes, bytes, "the seed spends the whole topic budget");
    }
    tx.commit().await.unwrap();
    drop(guard);
    Seeded {
        viewer: creator,
        pool: Arc::clone(&pool),
        perms: PermissionService::open(pool).await.unwrap(),
        dir,
    }
}

/// At the limits, use every voice setting and spend the given topic budget.
fn channel(
    strings: Strings,
    creator: Id,
    kind: ChannelKind,
    parent: Option<Id>,
    position: i64,
    topic_chars: usize,
) -> NewChannel {
    let full_voice = strings == Strings::Longest && kind == ChannelKind::Voice;
    NewChannel {
        id: Id::generate(),
        kind,
        name: strings.text(64, "general-chat"),
        topic: (topic_chars > 0 && strings == Strings::Longest)
            .then(|| strings.text(topic_chars, "")),
        parent_id: parent,
        position,
        voice_profile: (kind == ChannelKind::Voice).then_some(if full_voice {
            VoiceProfile::Music
        } else {
            VoiceProfile::Voice
        }),
        voice_bitrate: full_voice.then_some(510_000),
        user_limit: full_voice.then_some(99),
        created_by: creator,
    }
}

/// Production envelope with conservative token, grant, activity and avatar sizes.
async fn example(guild: Guild) -> v1::ServerEnvelope {
    let seeded = seed(guild).await;
    let longest = guild.strings == Strings::Longest;
    let activity = guild.strings.text(128, "");
    let mut snapshot = snapshot::build_with(&seeded.perms, seeded.viewer, |_| v1::Presence {
        status: i32::from(v1::PresenceStatus::Online),
        activity: activity.clone(),
        game_since_ms: (!activity.is_empty()).then_some(1_800_000_000_000),
    })
    .await
    .unwrap();
    for (n, member) in snapshot.members.iter_mut().enumerate() {
        if longest && let Some(user) = member.user.as_mut() {
            user.avatar_attachment_id = Some(id_to_bytes(Id::generate()));
        }
        if n >= MAX_CONNECTIONS
            && let Some(presence) = member.presence.as_mut()
        {
            presence.status = i32::from(v1::PresenceStatus::Offline);
            presence.activity.clear();
            presence.game_since_ms = None;
        }
    }
    let mut user = users::get(&mut seeded.pool.read().await.unwrap(), seeded.viewer)
        .await
        .unwrap()
        .unwrap();
    user.avatar_attachment_id = longest.then(Id::generate);
    connection::welcome_envelope(
        u32::MAX,
        &auth::Authenticated {
            user,
            resume_token: "t".repeat(64),
            session_id: Id::generate(),
            permissions: Permissions::all(),
            bot: false,
        },
        Id::generate(),
        &v1::ServerSettingsChanged {
            name: guild.strings.text(64, "Sideband"),
            has_public_icon: true,
            profile_sync: true,
            change: None,
        },
        Some(u64::MAX),
        snapshot,
    )
}

async fn welcome_len(guild: Guild) -> usize {
    example(guild).await.encoded_len()
}

/// Bytes per offline member, role, role held, channel with a full topic, and
/// channel without one.
async fn costs(strings: Strings) -> [usize; 5] {
    let base = Guild {
        strings,
        members: 300,
        roles: 0,
        held: 0,
        channels: 0,
        topics: Topics::Full,
    };
    let empty = welcome_len(base).await;
    let members = welcome_len(Guild {
        members: 1300,
        ..base
    })
    .await;
    let roles = welcome_len(Guild { roles: 100, ..base }).await;
    let held = welcome_len(Guild {
        roles: 10,
        held: 10,
        ..base
    })
    .await;
    let channels = welcome_len(Guild {
        channels: 50,
        ..base
    })
    .await;
    let topicless = welcome_len(Guild {
        channels: 50,
        topics: Topics::Absent,
        ..base
    })
    .await;
    let per_role = (roles - empty) / 100;
    [
        (members - empty) / 1000,
        per_role,
        (held - empty - 10 * per_role) / (10 * 300),
        (channels - empty) / 50,
        (topicless - empty) / 50,
    ]
}

/// Per-item costs, printed for the numbers in `docs/security.md` section 7.
/// Run with `--nocapture` to see them.
#[tokio::test]
async fn welcome_costs_per_member_role_and_channel() {
    let longest = costs(Strings::Longest).await;
    let typical = costs(Strings::Typical).await;
    let online = welcome_len(Guild {
        strings: Strings::Longest,
        members: MAX_CONNECTIONS,
        roles: 0,
        held: 0,
        channels: 0,
        topics: Topics::Absent,
    })
    .await;
    let alone = welcome_len(Guild {
        strings: Strings::Longest,
        members: 1,
        roles: 0,
        held: 0,
        channels: 0,
        topics: Topics::Absent,
    })
    .await;
    let read_state = read_state_len();
    let seat = seat_len();
    eprintln!(
        "[member, role, role held, channel, channel without topic] longest {longest:?} typical {typical:?}; \
         {MAX_CONNECTIONS} online longest members {online} B; one member alone {alone} B; \
         read state {read_state} B; voice seat {seat} B"
    );
    // Guard the individual costs in `docs/security.md` against growth.
    for (cost, stated) in longest.into_iter().zip([362, 440, 18, 4_450, 345]) {
        assert!(cost <= stated, "longest {longest:?}");
    }
    for (cost, stated) in typical.into_iter().zip([70, 45, 18, 90, 90]) {
        assert!(cost <= stated, "typical {typical:?}");
    }
    assert!(online <= 227_300, "{online}");
    assert!(read_state <= 45, "{read_state}");
    assert!(seat <= 140, "{seat}");
}

/// One guild channel's read state in the snapshot, with its field header, at
/// its largest. Guild channels carry no `unread_count`; DMs' read states are
/// dropped with their DMs when a `Welcome` would not fit.
fn read_state() -> v1::ReadState {
    v1::ReadState {
        channel_id: id_to_bytes(Id::generate()),
        last_read_message_id: id_to_bytes(Id::generate()),
        mention_count: u32::MAX,
        unread_count: 0,
    }
}

fn read_state_len() -> usize {
    read_state().encoded_len() + 2
}

/// One voice seat's `VoiceState` and audio `Track` in the snapshot, each with
/// its two-byte field header.
fn seat() -> (v1::VoiceState, v1::Track) {
    let id = || id_to_bytes(Id::generate());
    let state = v1::VoiceState {
        user_id: id(),
        conn_id: id(),
        channel_id: Some(id()),
        self_mute: true,
        self_deaf: true,
        server_mute: true,
    };
    let track = v1::Track {
        track_id: ss_net::media::MAX_TRACK_ID,
        user_id: id(),
        conn_id: id(),
        kind: i32::from(v1::TrackKind::Audio),
        codec: Some(v1::Codec {
            name: "opus".into(),
            sample_rate: 48_000,
            channels: 2,
            description: bytes::Bytes::new(),
        }),
        channel_id: id(),
        media_id: 0, // Voice uses the track ID directly.
        app_audio: false,
        renditions: Vec::new(),
    };
    (state, track)
}

fn seat_len() -> usize {
    let (state, track) = seat();
    state.encoded_len() + track.encoded_len() + 4
}

/// The typical example stated in `docs/security.md` section 7 fits one frame.
/// The longest one is
/// [`a_welcome_at_the_channel_and_role_caps_leaves_member_headroom`].
#[tokio::test]
async fn the_stated_welcome_examples_fit_one_frame() {
    let typical = welcome_len(Guild {
        strings: Strings::Typical,
        members: 8_000,
        roles: limits::MAX_ROLES - 3,
        held: 2,
        channels: 200,
        topics: Topics::Absent,
    })
    .await;
    eprintln!("typical example {typical} B");
    assert!(typical <= ss_proto::MAX_FRAME_LEN, "{typical} B");
}

/// Longest members, each holding five roles, in the audio-only example.
const HEADROOM_MEMBERS: usize = 1_000;

/// At the channel cap with the whole topic budget spent and at the role cap,
/// every string at its longest, every connection online with a full activity
/// and a voice seat, and a read state on every channel, a `Welcome` still has
/// room for [`HEADROOM_MEMBERS`].
#[tokio::test]
async fn a_welcome_at_the_channel_and_role_caps_leaves_member_headroom() {
    let guild = Guild {
        strings: Strings::Longest,
        members: HEADROOM_MEMBERS,
        roles: limits::MAX_ROLES - 3,
        held: 5,
        // The seeded category is the last channel the cap allows.
        channels: limits::MAX_CHANNELS - 1,
        topics: Topics::Spread(limits::CHANNEL_TOPIC_BYTES),
    };
    let mut welcome = example(guild).await;
    let Some(v1::server_envelope::Msg::Welcome(reply)) = welcome.msg.as_mut() else {
        unreachable!()
    };
    let snapshot = reply.snapshot.as_mut().unwrap();
    for _ in 0..MAX_CONNECTIONS {
        let (state, track) = seat();
        snapshot.voice_states.push(state);
        snapshot.tracks.push(track);
    }
    snapshot.read_states = (0..limits::MAX_CHANNELS).map(|_| read_state()).collect();
    let total = welcome.encoded_len();
    assert_eq!(total, welcome.encode_to_vec().len());
    let spare = ss_proto::MAX_FRAME_LEN.saturating_sub(total);
    eprintln!("at the caps: {total} B with {HEADROOM_MEMBERS} longest members, {spare} B spare");
    assert!(total <= ss_proto::MAX_FRAME_LEN, "{total} B");
}

/// The custom emoji set never travels in `Welcome`: only its 16-byte
/// revision marker does, so the bound holds whatever the size of the set.
#[tokio::test]
async fn the_custom_emoji_set_costs_the_welcome_only_its_marker() {
    let seeded = seed(Guild {
        strings: Strings::Typical,
        members: 1,
        roles: 0,
        held: 0,
        channels: 0,
        topics: Topics::Absent,
    })
    .await;
    let before = snapshot::build(&seeded.perms, seeded.viewer).await.unwrap();
    let marker = before.emoji_revision.clone().expect("a revision marker");
    assert_eq!(marker.len(), 16);
    let mut without = before.clone();
    without.emoji_revision = None;
    // Field header, length and the 16 bytes.
    assert_eq!(before.encoded_len() - without.encoded_len(), 18);
    {
        let mut guard = seeded.pool.write().await;
        for n in 0..300_u32 {
            let attachment = db::attachments::insert(
                &mut guard,
                db::NewAttachment {
                    id: Id::generate(),
                    uploader_id: seeded.viewer,
                    message_id: None,
                    filename: format!("emoji{n}.png"),
                    mime: "image/png".into(),
                    size: 4096,
                    sha256: [0; 32],
                    width: Some(128),
                    height: Some(128),
                    storage_path: format!("attachments/26/12/emoji{n}"),
                },
            )
            .await
            .unwrap();
            db::custom_emoji::insert(
                &mut guard,
                db::custom_emoji::NewEmoji {
                    id: Id::generate(),
                    name: format!("emoji{n}"),
                    attachment_id: attachment.id,
                    created_by: seeded.viewer,
                    animated: false,
                },
            )
            .await
            .unwrap();
        }
        ss_server::emoji::bump_revision(&mut guard).await.unwrap();
    }
    let after = snapshot::build(&seeded.perms, seeded.viewer).await.unwrap();
    assert_ne!(after.emoji_revision, before.emoji_revision);
    assert_eq!(after.encoded_len(), before.encoded_len());
}

/// Reactions add nothing to a `Welcome` (#79): history and search carry
/// them, never the snapshot, so the bound above holds with every message
/// reacted to at the ceilings.
#[tokio::test]
async fn reactions_leave_the_welcome_unchanged() {
    let seeded = seed(Guild {
        strings: Strings::Typical,
        members: 3,
        roles: 1,
        held: 1,
        channels: 2,
        topics: Topics::Absent,
    })
    .await;
    let mut conn = seeded.pool.write().await;
    let channel: Id = sqlx::query_scalar(
        "SELECT id FROM channels WHERE parent_id IS NOT NULL ORDER BY position LIMIT 1",
    )
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    let message = Id::generate();
    db::messages::insert_with_id(
        &mut conn,
        message,
        db::NewMessage {
            channel_id: channel,
            author_id: Some(seeded.viewer),
            webhook_id: None,
            webhook_name: None,
            content: "hello".into(),
            reply_to: None,
            mentions: Vec::new(),
            mentions_everyone: false,
        },
    )
    .await
    .unwrap();
    drop(conn);
    let len = async || {
        snapshot::build(&seeded.perms, seeded.viewer)
            .await
            .unwrap()
            .encoded_len()
    };
    let before = len().await;
    let mut conn = seeded.pool.write().await;
    for n in 0..100 {
        sqlx::query(
            "INSERT INTO message_reactions(message_id,user_id,emoji,created_at,custom_name)
             VALUES (?,?,?,1,?)",
        )
        .bind(message)
        .bind(seeded.viewer)
        .bind(format!("c:{}", Id::generate()))
        .bind(format!("{n:a>32}"))
        .execute(&mut *conn)
        .await
        .unwrap();
    }
    drop(conn);
    assert_eq!(len().await, before);
}
