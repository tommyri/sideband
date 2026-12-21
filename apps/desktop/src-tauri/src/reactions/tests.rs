//! Error mapping, and the whole path against a real server: counters on
//! the chat snapshot, live events for a second session, history, who
//! reacted, the limits and the refusals the toast explains.
use super::*;
use crate::chat::{ChatSnapshot, snapshot_for};
use ss_client_core::ServerAddr;

fn server_error(code: ErrorCode, message: &str) -> ss_client_core::Error {
    ss_client_core::Error::Server {
        code: code as i32,
        message: message.into(),
        retry_after: Some(Duration::from_millis(1500)),
        min_version: None,
        max_version: None,
    }
}

#[test]
fn refusals_map_to_the_reason_the_toast_gives() {
    use ReactionErrorCode as C;
    let cases = [
        (ErrorCode::MessageReactionLimit, "", false, C::MessageLimit),
        (ErrorCode::MemberReactionLimit, "", false, C::MemberLimit),
        (
            ErrorCode::Forbidden,
            "missing add reactions",
            false,
            C::Forbidden,
        ),
        (
            ErrorCode::RateLimited,
            "reacting too quickly",
            false,
            C::RateLimited,
        ),
        (
            ErrorCode::NotFound,
            "unknown message",
            false,
            C::MessageGone,
        ),
        (ErrorCode::NotFound, "unknown message", true, C::MessageGone),
        (
            ErrorCode::NotFound,
            "unknown custom emoji",
            true,
            C::EmojiRemoved,
        ),
        // A Unicode emoji is never a removed custom one.
        (
            ErrorCode::NotFound,
            "unknown custom emoji",
            false,
            C::MessageGone,
        ),
        (
            ErrorCode::Invalid,
            "a reaction must be a single emoji",
            false,
            C::Invalid,
        ),
        (ErrorCode::Internal, "", false, C::Failed),
        (ErrorCode::Conflict, "", false, C::Conflict),
    ];
    for (code, message, custom, expected) in cases {
        let error = command_error(server_error(code, message), custom);
        assert_eq!(error.code, expected, "{code:?} {message}");
    }
    let limited = command_error(server_error(ErrorCode::RateLimited, ""), false);
    assert_eq!(limited.retry_after_ms, Some(1500));
    assert_eq!(
        command_error(ss_client_core::Error::Disconnected, false).code,
        C::Disconnected
    );
    assert_eq!(
        command_error(ss_client_core::Error::Timeout, false).code,
        C::Timeout
    );
}

#[test]
fn errors_serialize_with_snake_case_codes_and_optional_details() {
    let mut error = ReactionError::new(ReactionErrorCode::MessageLimit, "full");
    error.limit = Some(50);
    assert_eq!(
        serde_json::to_value(&error).unwrap(),
        serde_json::json!({ "code": "message_limit", "message": "full", "limit": 50 })
    );
    assert_eq!(
        serde_json::to_value(ReactionError::disconnected()).unwrap()["code"],
        "disconnected"
    );
}

struct World {
    dir: tempfile::TempDir,
    address: ServerAddr,
    invite: String,
    fingerprint: ss_net::tls::Fingerprint,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("server.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = ss_server::tls::prepare(&ss_server::config::Config::default(), dir.path())
            .await
            .unwrap();
        let endpoint = ss_net::server::Endpoint::bind_resolver(
            "127.0.0.1:0".parse().unwrap(),
            identity.resolver(),
        )
        .unwrap();
        let server = Arc::new(
            ss_server::connection::Server::open(pool.clone())
                .await
                .unwrap(),
        );
        let quic = tokio::spawn(server.clone().run(endpoint.clone()));
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = ServerAddr {
            host: "127.0.0.1".into(),
            port: endpoint.local_addr().unwrap().port(),
            https_port: tcp.local_addr().unwrap().port(),
        };
        let https = tokio::spawn(ss_server::http::hardening::serve_tls(
            tcp,
            server.public_routes(),
            identity.https_config(),
            std::future::pending(),
        ));
        Self {
            dir,
            address,
            invite,
            fingerprint: identity.fingerprint_slot().load().unwrap(),
            tasks: vec![quic, https],
        }
    }

    /// A desktop shell signed in as the owner, in its own folder.
    async fn shell(&self, name: &str) -> AppState {
        self.member(name, "owner", &self.invite.clone()).await
    }

    /// A desktop shell signed in as `username`, who joins with `invite`.
    async fn member(&self, folder: &str, username: &str, invite: &str) -> AppState {
        let state = AppState::open(&self.dir.path().join(folder)).unwrap();
        ss_net::pins::PinStore::set(&*state.pins, &self.address.id().unwrap(), self.fingerprint)
            .unwrap();
        let client = Client::connect_with_storage(
            self.address.clone(),
            crate::test_support::member(&self.address, username, invite),
            state.pins.clone(),
            state.storage.clone(),
        )
        .await
        .unwrap();
        state.clients().insert(client).unwrap();
        state
    }

    fn server(&self) -> String {
        self.address.id().unwrap().as_str().to_owned()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

async fn wait_for(
    state: &AppState,
    server: &str,
    channel: &str,
    predicate: impl Fn(&ChatSnapshot) -> bool,
) -> ChatSnapshot {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(view) = snapshot_for(state, server, channel, None)
                && predicate(&view)
            {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the snapshot never matched")
}

fn counters(view: &ChatSnapshot) -> Vec<(String, u32, bool)> {
    view.messages
        .last()
        .map(|m| {
            m.reactions
                .iter()
                .map(|r| (r.emoji.clone(), r.count, r.me))
                .collect()
        })
        .unwrap_or_default()
}

fn input(server: &str, message: &str, emoji: &str, add: bool) -> ReactInput {
    ReactInput {
        server_id: server.into(),
        message_id: message.into(),
        emoji: emoji.into(),
        add,
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one end-to-end scenario against a real server"
)]
#[tokio::test]
async fn reactions_against_a_real_server() {
    let world = World::new().await;
    let server = world.server();
    let first = world.shell("first").await;
    let client = first.client(&world.address.id().unwrap()).unwrap();
    let channel = *client
        .state()
        .read()
        .channels
        .iter()
        .find(|(_, c)| c.kind == v1::ChannelKind::Text as i32)
        .unwrap()
        .0;
    let message = client
        .send_message(v1::SendMessage {
            channel_id: channel.as_bytes().to_vec().into(),
            content: "Doors open at 19:00".into(),
            ..Default::default()
        })
        .await
        .unwrap()
        .to_string();
    let channel = channel.to_string();
    let view = wait_for(&first, &server, &channel, |v| v.messages.len() == 1).await;
    assert!(view.reactions && view.can_react);
    assert_eq!(counters(&view), []);

    // Add two; the second with U+FE0F is one key with the bare heart.
    react_for(&first, input(&server, &message, "👍", true))
        .await
        .unwrap();
    react_for(&first, input(&server, &message, "❤️", true))
        .await
        .unwrap();
    let view = wait_for(&first, &server, &channel, |v| counters(v).len() == 2).await;
    assert_eq!(counters(&view)[0], ("👍".into(), 1, true));
    let heart = &view.messages[0].reactions[1];
    assert_eq!(heart.key, ss_core::reaction::key("❤"));
    // A repeated add is a no-op; removing names the bare heart.
    react_for(&first, input(&server, &message, "👍", true))
        .await
        .unwrap();
    react_for(&first, input(&server, &message, "❤", false))
        .await
        .unwrap();
    wait_for(&first, &server, &channel, |v| {
        counters(v) == vec![("👍".into(), 1, true)]
    })
    .await;

    // A second session reads the counters from history, then follows the
    // first session's changes live.
    let second = world.shell("second").await;
    crate::chat::message_context_for(&second, &server, &channel, &message)
        .await
        .unwrap();
    wait_for(&second, &server, &channel, |v| {
        counters(v) == vec![("👍".into(), 1, true)]
    })
    .await;
    let unknown = react_for(
        &first,
        input(&server, &message, "c:00000000000000000000000001", true),
    )
    .await
    .unwrap_err();
    assert_eq!(unknown.code, ReactionErrorCode::EmojiRemoved);
    react_for(&first, input(&server, &message, "🔥", true))
        .await
        .unwrap();
    wait_for(&second, &server, &channel, |v| {
        counters(v) == vec![("👍".into(), 1, true), ("🔥".into(), 1, true)]
    })
    .await;

    // Who reacted: the owner, as "you", still a member.
    let page = list_for(
        &first,
        ListReactionsInput {
            server_id: server.clone(),
            message_id: message.clone(),
            emoji: "🔥".into(),
            cursor: None,
            limit: Some(10),
        },
    )
    .await
    .unwrap();
    assert_eq!((page.emoji.as_str(), page.count), ("🔥", 1));
    assert_eq!(page.reactors.len(), 1);
    assert!(page.reactors[0].you && !page.reactors[0].left);
    assert_eq!(page.reactors[0].name, "owner");
    assert!(page.next.is_none());

    // Limits: the defaults and ceilings, a value above the ceiling refused,
    // then each limit refusing an add with the number in force.
    let limits = limits_for(&first, &server).await.unwrap();
    assert_eq!(
        (limits.limits.emoji_per_message, limits.limits.per_member),
        (50, 23)
    );
    assert_eq!(
        (
            limits.ceilings.emoji_per_message,
            limits.ceilings.per_member
        ),
        (100, 50)
    );
    let too_high = set_limits_for(
        &first,
        SetReactionLimitsInput {
            server_id: server.clone(),
            expected_revision: limits.revision.clone(),
            emoji_per_message: Some(101),
            per_member: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(too_high.code, ReactionErrorCode::Invalid);
    let set = set_limits_for(
        &first,
        SetReactionLimitsInput {
            server_id: server.clone(),
            expected_revision: limits.revision.clone(),
            emoji_per_message: Some(2),
            per_member: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(set.limits.emoji_per_message, 2);
    assert!(set.change.is_some());
    let projection = serde_json::to_value(&set).unwrap();
    let edits = projection["fieldChanges"].as_array().unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["field"], "emojiPerMessage");
    assert_eq!(edits[0]["actorUsername"], "owner");
    assert_eq!(edits[0]["actorName"], "owner");
    assert!(edits[0]["changedAtMs"].as_i64().unwrap() > 0);
    assert_ne!(set.revision, limits.revision);
    let conflict = set_limits_for(
        &first,
        SetReactionLimitsInput {
            server_id: server.clone(),
            expected_revision: limits.revision,
            emoji_per_message: None,
            per_member: Some(7),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(conflict.code, ReactionErrorCode::Conflict);
    assert_eq!(limits_for(&first, &server).await.unwrap(), set);
    let full = react_for(&first, input(&server, &message, "🎸", true))
        .await
        .unwrap_err();
    assert_eq!(
        (full.code, full.limit),
        (ReactionErrorCode::MessageLimit, Some(2))
    );
    set_limits_for(
        &first,
        SetReactionLimitsInput {
            server_id: server.clone(),
            expected_revision: set.revision,
            emoji_per_message: Some(50),
            per_member: Some(2),
        },
    )
    .await
    .unwrap();
    let mine = react_for(&first, input(&server, &message, "🎸", true))
        .await
        .unwrap_err();
    assert_eq!(
        (mine.code, mine.limit),
        (ReactionErrorCode::MemberLimit, Some(2))
    );
    // Removing one's own is always possible, and an unknown message is gone.
    react_for(&first, input(&server, &message, "🔥", false))
        .await
        .unwrap();
    wait_for(&second, &server, &channel, |v| counters(v).len() == 1).await;
    let gone = react_for(
        &first,
        input(&server, &Id::generate().to_string(), "👍", true),
    )
    .await
    .unwrap_err();
    assert_eq!(gone.code, ReactionErrorCode::MessageGone);
    let invalid = react_for(&first, input(&server, &message, "not an emoji", true))
        .await
        .unwrap_err();
    assert_eq!(invalid.code, ReactionErrorCode::Invalid);
    // Deleting the message removes its counters.
    client
        .delete_message(v1::DeleteMessage {
            message_id: message.parse::<Id>().unwrap().as_bytes().to_vec().into(),
        })
        .await
        .unwrap();
    let view = wait_for(&second, &server, &channel, |v| {
        v.messages.iter().all(|m| m.deleted || m.id != message)
    })
    .await;
    assert!(view.messages.iter().all(|m| m.reactions.is_empty()));
}

#[tokio::test]
async fn an_unknown_server_is_disconnected() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::open(dir.path()).unwrap();
    let server = ServerAddr::new("127.0.0.1", 1).unwrap().id().unwrap();
    let error = react_for(
        &state,
        input(server.as_str(), &Id::generate().to_string(), "👍", true),
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, ReactionErrorCode::Disconnected);
    let error = limits_for(&state, server.as_str()).await.unwrap_err();
    assert_eq!(error.code, ReactionErrorCode::Disconnected);
}

/// Every reactor with 🔥 on `message`, `limit` a page, and how many pages.
async fn every_reactor(
    shell: &AppState,
    server: &str,
    message: &str,
    limit: u32,
    count: u32,
) -> (Vec<(String, bool, bool)>, usize) {
    let mut cursor = None;
    let mut seen = Vec::new();
    let mut pages = 0;
    loop {
        let page = list_for(
            shell,
            ListReactionsInput {
                server_id: server.to_owned(),
                message_id: message.to_owned(),
                emoji: "🔥".into(),
                cursor: cursor.take(),
                limit: Some(limit),
            },
        )
        .await
        .unwrap();
        pages += 1;
        assert_eq!(page.count, count);
        seen.extend(page.reactors.into_iter().map(|r| (r.name, r.you, r.left)));
        match page.next {
            Some(next) => cursor = Some(next),
            None => return (seen, pages),
        }
        assert!(pages < 5, "paging never ended");
    }
}

/// Who reacted names each member as the message author line does: the
/// display name, else the username, from the server (T-129).
#[tokio::test]
async fn who_reacted_names_members_as_the_author_line_does() {
    let world = World::new().await;
    let server = world.server();
    let owner = world.shell("owner").await;
    let client = owner.client(&world.address.id().unwrap()).unwrap();
    let invite = client
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap()
        .code;
    client
        .update_profile(v1::UpdateProfile {
            avatar_revision: 1,
            display_name: "Alex".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let channel = *client
        .state()
        .read()
        .channels
        .iter()
        .find(|(_, c)| c.kind == v1::ChannelKind::Text as i32)
        .unwrap()
        .0;
    let message = client
        .send_message(v1::SendMessage {
            channel_id: channel.as_bytes().to_vec().into(),
            content: "Names".into(),
            ..Default::default()
        })
        .await
        .unwrap()
        .to_string();
    let bob = world.member("bob", "bob", &invite).await;
    bob.client(&world.address.id().unwrap())
        .unwrap()
        .update_profile(v1::UpdateProfile {
            avatar_revision: 1,
            display_name: "Bobby".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let carol = world.member("carol", "carol", &invite).await;
    for shell in [&owner, &bob, &carol] {
        react_for(shell, input(&server, &message, "🔥", true))
            .await
            .unwrap();
    }
    let view = wait_for(&owner, &server, &channel.to_string(), |v| {
        counters(v) == vec![("🔥".into(), 3, true)]
    })
    .await;
    let author = view.messages.last().unwrap();
    assert_eq!(
        author
            .author_name
            .as_deref()
            .filter(|name| !name.is_empty()),
        Some("Alex")
    );
    let (mut seen, _) = every_reactor(&owner, &server, &message, 10, 3).await;
    seen.sort();
    assert_eq!(
        seen,
        [
            ("Alex".into(), true, false),
            ("Bobby".into(), false, false),
            // Registration stores the username as the display name.
            ("carol".into(), false, false),
        ]
    );
}

/// Who reacted, page by page, with a reactor missing from the member list
/// marked as having left (the test server sends no `MemberLeft` for a kick
/// or ban, so the list is trimmed by hand); and a removed
/// custom emoji told apart from a deleted message by the server's own words
/// (the protocol has no other signal; see `command_error`).
#[tokio::test]
async fn who_reacted_pages_and_marks_reactors_missing_from_the_member_list() {
    let world = World::new().await;
    let server = world.server();
    let owner = world.shell("owner").await;
    let client = owner.client(&world.address.id().unwrap()).unwrap();
    let invite = client
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap()
        .code;
    let channel = *client
        .state()
        .read()
        .channels
        .iter()
        .find(|(_, c)| c.kind == v1::ChannelKind::Text as i32)
        .unwrap()
        .0;
    let message = client
        .send_message(v1::SendMessage {
            channel_id: channel.as_bytes().to_vec().into(),
            content: "Who is coming?".into(),
            ..Default::default()
        })
        .await
        .unwrap()
        .to_string();
    let mut alice = None;
    for name in ["alice", "bob", "carol"] {
        let shell = world.member(name, name, &invite).await;
        react_for(&shell, input(&server, &message, "🔥", true))
            .await
            .unwrap();
        if name == "alice" {
            let state = shell.client(&world.address.id().unwrap()).unwrap().state();
            let own = state.read().own_user.as_ref().unwrap().id.clone();
            alice = Some(Id::try_from(own.as_ref()).unwrap());
        }
    }
    react_for(&owner, input(&server, &message, "🔥", true))
        .await
        .unwrap();
    let channel = channel.to_string();
    wait_for(&owner, &server, &channel, |v| {
        counters(v) == vec![("🔥".into(), 4, true)]
    })
    .await;

    // Two names a page: two pages or more, every reactor once.
    let (mut seen, pages) = every_reactor(&owner, &server, &message, 2, 4).await;
    seen.sort();
    assert_eq!(
        seen,
        [
            ("alice".into(), false, false),
            ("bob".into(), false, false),
            ("carol".into(), false, false),
            ("owner".into(), true, false),
        ]
    );
    assert!(pages >= 2);

    // Alice leaves the server: once the member list no longer holds her (as
    // after `MemberLeft`), her reaction stays, marked.
    let page = client
        .list_reactions(v1::ListReactions {
            message_id: message_bytes(&message).unwrap(),
            emoji: Some(reactions::emoji("🔥")),
            cursor: None,
            limit: 10,
        })
        .await
        .unwrap();
    let mut view = client.state().snapshot();
    view.members.remove(&alice.unwrap());
    let page = reactor_views(&view, &page.reactors);
    let mut marked: Vec<_> = page.into_iter().map(|r| (r.name, r.left)).collect();
    marked.sort();
    assert_eq!(
        marked,
        [
            ("alice".into(), true),
            ("bob".into(), false),
            ("carol".into(), false),
            ("owner".into(), false),
        ]
    );

    // A custom emoji the server lacks, on a message that exists: removed.
    // The same on a message that does not: gone, as the server checks the
    // message first.
    let removed = react_for(
        &owner,
        input(&server, &message, "c:00000000000000000000000001", true),
    )
    .await
    .unwrap_err();
    assert_eq!(removed.code, ReactionErrorCode::EmojiRemoved);
    let gone = react_for(
        &owner,
        input(
            &server,
            &Id::generate().to_string(),
            "c:00000000000000000000000001",
            true,
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(gone.code, ReactionErrorCode::MessageGone);
}
