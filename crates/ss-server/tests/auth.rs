//! Profile registration, sign-in, sessions, and the authenticated control
//! stream. These tests drive `Auth` and `ss-net` directly.

mod common;

use ss_core::{Id, Permissions, Timestamp};
use ss_net::{
    client,
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::v1::{self, client_envelope::Msg, server_envelope::Msg as Event};
use ss_server::{
    auth::{self, Auth},
    connection,
    db::{self, NewBan, NewInvite, bans, invites, sessions, users},
    handlers,
};
use std::{
    net::{IpAddr, Ipv4Addr},
    process::Output,
    sync::Arc,
    time::Duration,
};
use tokio::{task::JoinHandle, time::timeout};

const DEADLINE: Duration = Duration::from_secs(5);
const SESSION_TTL_MS: i64 = 90 * 24 * 60 * 60 * 1000;

struct Accounts {
    _dir: tempfile::TempDir,
    pool: Arc<db::Pool>,
    auth: Auth,
    code: String,
}

impl Accounts {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            db::Pool::open(dir.path().join("socialspeak.db"))
                .await
                .unwrap(),
        );
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let auth = Auth::new(Arc::clone(&pool));
        Self {
            _dir: dir,
            pool,
            auth,
            code,
        }
    }

    async fn register(&self, code: &str, username: &str) -> auth::Authenticated {
        self.attempt(&register(code, username), 1).await.unwrap()
    }

    /// One profile `Hello` from the address `peer(from)`.
    async fn attempt(
        &self,
        hello: &v1::Hello,
        from: u8,
    ) -> Result<auth::Authenticated, auth::Error> {
        common::try_enroll_from(&self.auth, common::NO_SERVER, hello, peer(from)).await
    }
}

fn peer(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, last))
}

fn register(code: &str, username: &str) -> v1::Hello {
    common::member(username, code, "test")
}

fn login(username: &str) -> v1::Hello {
    common::member(username, "", "test")
}

fn session_token(token: &str) -> v1::Hello {
    v1::Hello {
        protocol_version: ss_proto::PROTOCOL_VERSION,
        auth: Some(v1::hello::Auth::SessionToken(token.into())),
        ..Default::default()
    }
}

fn resume_token(token: &str) -> v1::Hello {
    v1::Hello {
        protocol_version: ss_proto::PROTOCOL_VERSION,
        auth: Some(v1::hello::Auth::ResumeToken(token.into())),
        ..Default::default()
    }
}

#[tokio::test]
async fn register_accepts_the_owner_code_and_rejects_bad_invites() {
    let accounts = Accounts::new().await;
    let again = auth::ensure_owner_invite(&accounts.pool)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(again, accounts.code);
    let rotated = auth::create_owner_invite(&accounts.pool).await.unwrap();
    assert_ne!(rotated, accounts.code);

    let stale = accounts
        .attempt(&register(&accounts.code, "ada"), 1)
        .await
        .unwrap_err();
    assert!(matches!(stale, auth::Error::InvalidInvite));

    let owner = accounts.register(&rotated, "ada").await;
    assert_eq!(owner.user.username, "ada");
    assert_eq!(owner.resume_token.len(), 43);
    assert!(owner.permissions.contains(Permissions::ADMINISTRATOR));
    assert!(owner.permissions.contains(Permissions::VIEW_CHANNEL));
    assert!(matches!(
        auth::create_owner_invite(&accounts.pool).await,
        Err(auth::Error::OwnerExists)
    ));

    insert_invite(&accounts, owner.user.id, "once", Some(1), None).await;
    let member = accounts.register("once", "bea").await;
    assert!(!member.permissions.contains(Permissions::ADMINISTRATOR));
    assert!(member.permissions.contains(Permissions::SPEAK));
    let used = accounts
        .attempt(&register("once", "cyr"), 1)
        .await
        .unwrap_err();
    assert!(matches!(used, auth::Error::InvalidInvite));

    insert_invite(
        &accounts,
        owner.user.id,
        "old",
        None,
        Some(Timestamp::from_millis(1)),
    )
    .await;
    let expired = accounts
        .attempt(&register("old", "dee"), 4)
        .await
        .unwrap_err();
    assert!(matches!(expired, auth::Error::InvalidInvite));

    let revoked = insert_invite(&accounts, owner.user.id, "gone", None, None).await;
    {
        let mut conn = accounts.pool.write().await;
        invites::revoke(&mut conn, revoked.id, Timestamp::now())
            .await
            .unwrap();
    }
    let revoked = accounts
        .attempt(&register("gone", "eve"), 5)
        .await
        .unwrap_err();
    assert!(matches!(revoked, auth::Error::InvalidInvite));

    insert_invite(&accounts, owner.user.id, "spare", None, None).await;
    let duplicate = accounts
        .attempt(&common::member_as("eve", "ada", "spare", "test"), 6)
        .await
        .unwrap_err();
    assert!(matches!(duplicate, auth::Error::Conflict));
    assert_eq!(user_count(&accounts).await, 2);
}

#[tokio::test]
async fn sign_in_tokens_bans_and_disabled_accounts() {
    let accounts = Accounts::new().await;
    let owner = accounts.register(&accounts.code, "ada").await;
    // A profile that is not enrolled cannot sign in, whatever name it has in mind.
    let stranger = common::sign_in_only(login("eve"), common::NO_SERVER, &common::DIRECT);
    let unknown = common::direct(&accounts.auth, &stranger, peer(1), &common::DIRECT)
        .await
        .unwrap_err();
    assert!(matches!(unknown, auth::Error::InvalidProfile));
    // A proof signed for one connection is refused on any other.
    let elsewhere = common::sign(login("ada"), common::NO_SERVER, &[1; 32]);
    let replayed = common::direct(&accounts.auth, &elsewhere, peer(1), &[2; 32])
        .await
        .unwrap_err();
    assert!(matches!(replayed, auth::Error::InvalidProfile));
    // Without the connection's exporter there is no profile sign-in at all.
    let unbound = accounts.auth.hello(&elsewhere).await.unwrap_err();
    assert!(matches!(unbound, auth::Error::InvalidProfile));
    assert_eq!(session_count(&accounts, owner.user.id).await, 1);

    let logged_in = accounts.attempt(&login("ada"), 1).await.unwrap();
    assert_eq!(logged_in.user.id, owner.user.id);
    assert_ne!(logged_in.resume_token, owner.resume_token);
    let resumed = accounts
        .auth
        .hello(&session_token(&logged_in.resume_token))
        .await
        .unwrap();
    assert_eq!(resumed.user.id, owner.user.id);
    assert_eq!(resumed.resume_token, logged_in.resume_token);
    {
        let mut conn = accounts.pool.write().await;
        let stored = sessions::list_for_user(&mut conn, owner.user.id)
            .await
            .unwrap();
        assert!(stored.iter().all(|session| {
            session.token_hash != logged_in.resume_token && session.token_hash.len() == 64
        }));
    }
    let via_resume = accounts
        .auth
        .hello(&resume_token(&logged_in.resume_token))
        .await
        .unwrap();
    assert_eq!(via_resume.user.id, owner.user.id);
    assert!(session_expiry_is_sliding(&accounts, owner.user.id).await);

    expire_sessions(&accounts).await;
    let expired = accounts
        .auth
        .hello(&session_token(&logged_in.resume_token))
        .await
        .unwrap_err();
    assert!(matches!(expired, auth::Error::Unauthenticated));

    let fresh = accounts.attempt(&login("ada"), 2).await.unwrap();
    let expired_ban = Timestamp::from_millis(1);
    insert_ban(&accounts, owner.user.id, Some(expired_ban)).await;
    accounts
        .auth
        .hello(&session_token(&fresh.resume_token))
        .await
        .unwrap();
    let until = Timestamp::from_millis(Timestamp::now().as_millis() + 60_000);
    let ban = insert_ban(&accounts, owner.user.id, Some(until)).await;
    let banned = accounts
        .auth
        .hello(&session_token(&fresh.resume_token))
        .await
        .unwrap_err();
    match banned {
        auth::Error::Banned { message } => {
            assert!(
                message.contains(&until.as_millis().to_string()),
                "{message}"
            );
        }
        other => panic!("expected a ban, got {other}"),
    }
    {
        let mut conn = accounts.pool.write().await;
        bans::lift(&mut conn, ban.id, Timestamp::now())
            .await
            .unwrap();
        users::set_disabled(&mut conn, owner.user.id, Some(Timestamp::now()))
            .await
            .unwrap();
    }
    let disabled = accounts.attempt(&login("ada"), 3).await.unwrap_err();
    assert!(matches!(disabled, auth::Error::Disabled));
}

#[tokio::test]
async fn sign_in_attempts_are_limited_per_address() {
    // `limiter::IP_BURST` and `IP_PERIOD`: five at once, then one per 12 s.
    const PERIOD: std::time::Duration = std::time::Duration::from_secs(12);
    // `governor`'s clock and `std::time::Instant` are separate reads of the
    // monotonic clock.
    const CLOCK_SLACK: std::time::Duration = std::time::Duration::from_millis(10);
    let accounts = Accounts::new().await;
    // The first slot frees `PERIOD` after it was spent, so the wait is bounded
    // by the time the burst actually took, not by a fixed window.
    let started = std::time::Instant::now();
    for _ in 0..5 {
        let error = accounts.attempt(&login("ghost"), 8).await.unwrap_err();
        assert!(matches!(error, auth::Error::InvalidInvite));
    }
    let limited = accounts.attempt(&login("ghost"), 8).await.unwrap_err();
    let elapsed = started.elapsed();
    let auth::Error::RateLimited { retry_after } = limited else {
        panic!("expected a rate limit, got {limited:?}");
    };
    assert!(
        retry_after <= PERIOD,
        "waits longer than one period: {retry_after:?}"
    );
    assert!(
        retry_after + elapsed + CLOCK_SLACK >= PERIOD,
        "the first slot came back early: wait {retry_after:?} after a {elapsed:?} burst"
    );
    let other = accounts.attempt(&login("ghost"), 9).await.unwrap_err();
    assert!(matches!(other, auth::Error::InvalidInvite));
}

#[tokio::test]
async fn usernames_follow_the_rules() {
    let accounts = Accounts::new().await;
    for username in ["ab", "👩🏾‍💻🎮", "has space", "ab\u{200b}c", &"n".repeat(33)] {
        let error = accounts
            .attempt(&register(&accounts.code, username), 1)
            .await
            .unwrap_err();
        assert!(
            matches!(error, auth::Error::Invalid(_)),
            "{username}: {error}"
        );
    }
    assert_eq!(user_count(&accounts).await, 0);
    let boundary = "👩🏾‍💻".repeat(32);
    let registered = accounts
        .attempt(&register(&accounts.code, &boundary), 2)
        .await
        .unwrap();
    assert_eq!(registered.user.username, boundary);
}

#[tokio::test]
async fn authenticated_hello_answers_ping_and_requires_voice_for_video() {
    let quic = Quic::new().await;
    for protocol_version in [1, 99] {
        let (connection, mut stream) = quic.connect().await;
        let unsupported = stream.signed(login("ada"));
        let rejected = command(
            &mut stream,
            1,
            Msg::Hello(v1::Hello {
                protocol_version,
                ..unsupported
            }),
        )
        .await;
        assert_eq!(
            error_code(&rejected),
            i32::from(v1::ErrorCode::ProtocolVersion)
        );
        drop(connection);
    }

    let (_connection, mut stream) = quic.connect().await;
    let hello = stream.signed(register(&quic.code, "ada"));
    let welcome = command(&mut stream, 1, Msg::Hello(hello)).await;
    let Event::Welcome(welcome) = welcome.msg.unwrap() else {
        panic!("expected Welcome");
    };
    let user = welcome.user.unwrap();
    assert_eq!(user.username, "ada");
    assert_eq!(user.id.len(), 16);
    assert_eq!(welcome.resume_token.len(), 43);
    let snapshot = welcome.snapshot.expect("snapshot");
    assert_eq!(snapshot.channels.len(), 3);
    assert_eq!(welcome.server_info.unwrap().name, "SocialSpeak");

    let pong = command(&mut stream, 2, Msg::Ping(v1::Ping { sent_at: 42 })).await;
    let Event::Pong(pong) = pong.msg.unwrap() else {
        panic!("expected Pong");
    };
    assert_eq!(pong.sent_at, 42);

    let video_denied = command(
        &mut stream,
        3,
        Msg::SubscribeTrack(v1::SubscribeTrack::default()),
    )
    .await;
    assert_eq!(error_code(&video_denied), i32::from(v1::ErrorCode::Invalid));
    match video_denied.msg.unwrap() {
        Event::Error(error) => assert_eq!(error.message, "join voice before using video"),
        other => panic!("expected an error, got {other:?}"),
    }

    let (_again, mut again) = quic.connect().await;
    let resumed = command(
        &mut again,
        1,
        Msg::Hello(session_token(&welcome.resume_token)),
    )
    .await;
    let Event::Welcome(resumed) = resumed.msg.unwrap() else {
        panic!("expected Welcome");
    };
    assert_eq!(resumed.user.unwrap().id, user.id);
}

#[tokio::test]
async fn a_banned_hello_is_rejected_and_the_connection_closes() {
    let quic = Quic::new().await;
    let owner = common::enroll(&quic.pool, quic.port, &register(&quic.code, "ada")).await;
    let until = Timestamp::from_millis(Timestamp::now().as_millis() + 60_000);
    insert_ban_on(&quic.pool, owner.user.id, Some(until)).await;
    let (connection, mut stream) = quic.connect().await;
    let hello = stream.signed(login("ada"));
    let banned = command(&mut stream, 1, Msg::Hello(hello)).await;
    assert_eq!(error_code(&banned), i32::from(v1::ErrorCode::Banned));
    match banned.msg.unwrap() {
        Event::Error(error) => assert!(error.message.contains(&until.as_millis().to_string())),
        other => panic!("expected an error, got {other:?}"),
    }
    timeout(DEADLINE, connection.quic().closed())
        .await
        .expect("connection closed");
}

#[tokio::test]
#[allow(clippy::too_many_lines, reason = "one operator session, step by step")]
async fn cli_prints_an_owner_invite_and_deletes_accounts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_str().unwrap().to_owned();
    let owner_invite = || {
        succeed(&["invite", "create", "--owner", "--data-dir", path.as_str()])
            .lines()
            .next()
            .unwrap()
            .trim()
            .strip_prefix("owner invite: ")
            .unwrap()
            .to_owned()
    };
    let delete = |username: &str| {
        CommandOutput::run(&[
            "user",
            "delete",
            "--username",
            username,
            "--data-dir",
            &path,
        ])
    };
    let code = owner_invite();
    let pool = Arc::new(
        db::Pool::open(dir.path().join("socialspeak.db"))
            .await
            .unwrap(),
    );
    let accounts = Accounts {
        _dir: tempfile::tempdir().unwrap(),
        auth: Auth::new(Arc::clone(&pool)),
        pool,
        code,
    };
    let ada = accounts.register(&accounts.code, "ada").await;
    let denied = CommandOutput::run(&["invite", "create", "--owner", "--data-dir", path.as_str()]);
    assert!(!denied.output.status.success());
    let stderr = String::from_utf8(denied.output.stderr).unwrap();
    assert!(
        stderr.contains("an owner is already registered"),
        "{stderr}"
    );

    // Bea joins, signs in on a second device session, becomes an admin,
    // creates a channel and an invite, and posts a message.
    insert_invite(&accounts, ada.user.id, "for-bea", Some(1), None).await;
    let bea = accounts.register("for-bea", "bea").await;
    accounts.attempt(&login("bea"), 2).await.unwrap();
    let from_bea = insert_invite(&accounts, bea.user.id, "from-bea", None, None).await;
    let channel = Id::generate();
    let message = {
        let mut conn = accounts.pool.write().await;
        db::roles::assign(&mut conn, bea.user.id, db::ADMIN_ROLE_ID)
            .await
            .unwrap();
        db::channels::insert(
            &mut conn,
            db::NewChannel {
                id: channel,
                kind: ss_core::ChannelKind::Text,
                name: "plans".into(),
                topic: None,
                parent_id: None,
                position: 9,
                voice_profile: None,
                voice_bitrate: None,
                user_limit: None,
                created_by: bea.user.id,
            },
        )
        .await
        .unwrap();
        db::messages::insert(
            &mut conn,
            db::NewMessage {
                channel_id: channel,
                author_id: Some(bea.user.id),
                webhook_id: None,
                webhook_name: None,
                content: "see you friday".into(),
                reply_to: None,
                mentions: vec![ada.user.id],
                mentions_everyone: false,
            },
        )
        .await
        .unwrap()
    };

    let deleted = delete("Bea");
    assert!(deleted.output.status.success());
    let deleted = String::from_utf8(deleted.output.stdout).unwrap();
    assert_eq!(
        deleted.lines().collect::<Vec<_>>(),
        [
            format!("deleted Bea ({})", bea.user.id).as_str(),
            "2 session(s) ended, 1 invite(s) revoked; messages kept",
        ]
    );
    {
        let mut conn = accounts.pool.write().await;
        // The row stays as a tombstone under a name nobody can register.
        let gone = users::get(&mut conn, bea.user.id).await.unwrap().unwrap();
        assert_eq!(
            gone.username,
            format!("deleted-{}", bea.user.id.to_string().to_ascii_lowercase())
        );
        assert_eq!(gone.display_name, "Deleted member");
        assert!(gone.disabled_at.is_some() && gone.deleted_at.is_some());
        assert!(
            users::get_by_username(&mut conn, "bea")
                .await
                .unwrap()
                .is_none()
        );
        // Her message, its mention and her channel are untouched.
        let kept = db::messages::get(&mut conn, message.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(kept, message);
        assert_eq!(kept.author_id, Some(bea.user.id));
        assert_eq!(
            db::messages::mentions(&mut conn, message.id).await.unwrap(),
            [ada.user.id]
        );
        let plans = db::channels::get(&mut conn, channel)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(plans.created_by, bea.user.id);
        assert!(plans.deleted_at.is_none());
        // Everything that let her in is gone.
        assert_eq!(
            sessions::list_for_user(&mut conn, bea.user.id)
                .await
                .unwrap(),
            []
        );
        assert!(
            db::roles::roles_for_user(&mut conn, bea.user.id)
                .await
                .unwrap()
                .iter()
                .all(|role| role.id != db::ADMIN_ROLE_ID)
        );
        for count in [
            "SELECT COUNT(*) FROM profile_memberships",
            "SELECT COUNT(*) FROM profile_devices",
        ] {
            let rows: i64 = sqlx::query_scalar(count)
                .fetch_one(&mut *conn)
                .await
                .unwrap();
            assert_eq!(rows, 1, "only ada is left: {count}");
        }
        let revoked = invites::get(&mut conn, from_bea.id).await.unwrap().unwrap();
        assert!(revoked.revoked_at.is_some());
        let audit = db::audit_log::recent(&mut conn, 1).await.unwrap();
        assert_eq!(audit[0].action, "user.delete");
        assert_eq!(audit[0].actor_id, None);
        assert_eq!(audit[0].target_id, Some(bea.user.id));
        assert_eq!(audit[0].details, r#"{"username":"bea"}"#);
    }
    let stale = accounts
        .auth
        .hello(&session_token(&bea.resume_token))
        .await
        .unwrap_err();
    assert!(matches!(stale, auth::Error::Unauthenticated));
    // Her profile no longer has an account here: it needs an invite again.
    let orphan = accounts.attempt(&login("bea"), 3).await.unwrap_err();
    assert!(matches!(orphan, auth::Error::InvalidInvite));
    insert_invite(&accounts, ada.user.id, "again", Some(1), None).await;
    let again = accounts
        .attempt(&register("again", "bea"), 3)
        .await
        .unwrap();
    assert_ne!(again.user.id, bea.user.id);
    assert!(!again.permissions.contains(Permissions::ADMINISTRATOR));

    // Unknown names, tombstones and bots are refused.
    handlers::bots::create_account(&accounts.pool, None, "dice", "", Permissions::EVERYONE)
        .await
        .unwrap();
    let tombstone = format!("deleted-{}", bea.user.id.to_string().to_ascii_lowercase());
    for (username, reason) in [
        ("nobody", "unknown user"),
        (tombstone.as_str(), "already deleted"),
        ("dice", "bots are not deleted"),
    ] {
        let refused = delete(username);
        assert!(!refused.output.status.success(), "{username}");
        let stderr = String::from_utf8(refused.output.stderr).unwrap();
        assert!(stderr.contains(reason), "{username}: {stderr}");
    }

    // With the last member gone the server can be claimed again, although
    // tombstones and a bot are still in the table.
    assert!(delete("bea").output.status.success());
    let last = delete("ada");
    assert!(last.output.status.success());
    let last = String::from_utf8(last.output.stdout).unwrap();
    assert!(last.contains("no member is left"), "{last}");
    let reclaimed = accounts.register(&owner_invite(), "ada").await;
    assert_ne!(reclaimed.user.id, ada.user.id);
    assert!(reclaimed.permissions.contains(Permissions::ADMINISTRATOR));
}

async fn insert_invite(
    accounts: &Accounts,
    created_by: Id,
    code: &str,
    max_uses: Option<i64>,
    expires_at: Option<Timestamp>,
) -> db::Invite {
    let mut conn = accounts.pool.write().await;
    invites::insert(
        &mut conn,
        NewInvite {
            id: Id::generate(),
            code: code.into(),
            created_by,
            max_uses,
            expires_at,
        },
    )
    .await
    .unwrap()
}

async fn insert_ban(accounts: &Accounts, user_id: Id, expires_at: Option<Timestamp>) -> db::Ban {
    insert_ban_on(&accounts.pool, user_id, expires_at).await
}

async fn insert_ban_on(pool: &db::Pool, user_id: Id, expires_at: Option<Timestamp>) -> db::Ban {
    let mut conn = pool.write().await;
    bans::insert(
        &mut conn,
        NewBan {
            id: Id::generate(),
            user_id,
            banned_by: user_id,
            reason: None,
            expires_at,
        },
    )
    .await
    .unwrap()
}

async fn user_count(accounts: &Accounts) -> i64 {
    let mut conn = accounts.pool.write().await;
    users::count(&mut conn).await.unwrap()
}

async fn session_count(accounts: &Accounts, user_id: Id) -> usize {
    let mut conn = accounts.pool.write().await;
    sessions::list_for_user(&mut conn, user_id)
        .await
        .unwrap()
        .len()
}

async fn session_expiry_is_sliding(accounts: &Accounts, user_id: Id) -> bool {
    let mut conn = accounts.pool.write().await;
    let stored = sessions::list_for_user(&mut conn, user_id).await.unwrap();
    let now = Timestamp::now().as_millis();
    stored.into_iter().any(|session| {
        let Some(expires) = session.expires_at else {
            return false;
        };
        let expires = expires.as_millis();
        expires >= now + SESSION_TTL_MS - 60_000 && expires <= now + SESSION_TTL_MS + 60_000
    })
}

async fn expire_sessions(accounts: &Accounts) {
    let mut conn = accounts.pool.write().await;
    sqlx::query("UPDATE sessions SET expires_at = 1")
        .execute(&mut *conn)
        .await
        .unwrap();
}

struct Quic {
    endpoint: Endpoint,
    port: u16,
    pins: Arc<MemoryPinStore>,
    task: JoinHandle<()>,
    pool: Arc<db::Pool>,
    code: String,
    _dir: tempfile::TempDir,
}

impl Quic {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            db::Pool::open(dir.path().join("socialspeak.db"))
                .await
                .unwrap(),
        );
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(
            &ServerId::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap(),
            fingerprint,
        )
        .unwrap();
        let server = Arc::new(connection::Server::open(Arc::clone(&pool)).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        Self {
            port: endpoint.local_addr().unwrap().port(),
            endpoint,
            pins,
            task,
            pool,
            code,
            _dir: dir,
        }
    }

    async fn connect(&self) -> (ss_net::Connection, common::Stream) {
        let mut connection = timeout(
            DEADLINE,
            client::connect("127.0.0.1", self.port, self.pins.clone()),
        )
        .await
        .unwrap()
        .unwrap();
        let stream = common::Stream::open(&mut connection).await;
        (connection, stream)
    }
}

impl Drop for Quic {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test ended");
        self.task.abort();
    }
}

async fn command(stream: &mut common::Stream, request_id: u32, msg: Msg) -> v1::ServerEnvelope {
    stream
        .send(&v1::ClientEnvelope {
            request_id,
            msg: Some(msg),
        })
        .await
        .unwrap();
    timeout(DEADLINE, stream.recv()).await.unwrap().unwrap()
}

fn error_code(envelope: &v1::ServerEnvelope) -> i32 {
    match &envelope.msg {
        Some(Event::Error(error)) => error.code,
        other => panic!("expected an error, got {other:?}"),
    }
}

struct CommandOutput {
    output: Output,
}

impl CommandOutput {
    fn run(args: &[&str]) -> Self {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_ss-server"))
            .args(args)
            .output()
            .unwrap();
        Self { output }
    }
}

fn succeed(args: &[&str]) -> String {
    let command = CommandOutput::run(args);
    let stderr = String::from_utf8_lossy(&command.output.stderr);
    assert!(
        command.output.status.success(),
        "status {:?}\n{stderr}",
        command.output.status
    );
    String::from_utf8(command.output.stdout).unwrap()
}

#[tokio::test]
async fn unicode_usernames_keep_case_but_lookup_and_registration_fold_it() {
    let accounts = Accounts::new().await;
    let owner = accounts
        .register(&accounts.code, "A\u{30a}seStraße🎮")
        .await;
    assert_eq!(owner.user.username, "ÅseStraße🎮");
    assert_eq!(owner.user.display_name, owner.user.username);
    let mut conn = accounts.pool.read().await.unwrap();
    let found = users::get_by_username(&mut conn, "åseSTRASSE🎮")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, owner.user.id);
    assert!(
        users::get_by_username(&mut conn, "ÅseStraßе🎮")
            .await
            .unwrap()
            .is_none()
    ); // Cyrillic е
    drop(conn);
    insert_invite(&accounts, owner.user.id, "unicode", None, None).await;
    for name in ["ÅseStraße🎮", "åseSTRASSE🎮", "ÅseStraßе🎮"] {
        assert!(matches!(
            accounts.attempt(&register("unicode", name), 2).await,
            Err(auth::Error::Conflict)
        ));
    }
}

#[tokio::test]
async fn confusable_usernames_cannot_register() {
    let accounts = Accounts::new().await;
    let owner = accounts.register(&accounts.code, "mike").await;
    insert_invite(&accounts, owner.user.id, "lookalikes", None, None).await;
    for (index, lookalike) in ["rnike", "m1ke", "mlke", "MIKE", "mіke"]
        .into_iter()
        .enumerate()
    {
        let error = accounts
            .attempt(
                &register("lookalikes", lookalike),
                60 + u8::try_from(index).unwrap(),
            )
            .await
            .unwrap_err();
        assert!(
            matches!(error, auth::Error::Conflict),
            "{lookalike}: {error:?}"
        );
    }
    accounts
        .attempt(&register("lookalikes", "mika"), 70)
        .await
        .unwrap();
}

#[tokio::test]
async fn debug_output_never_shows_tokens() {
    let accounts = Accounts::new().await;
    let owner = accounts.register(&accounts.code, "ada").await;
    let text = format!("{owner:?}");
    assert!(!text.contains(&owner.resume_token), "{text}");
    assert!(text.contains("<redacted>"));
    let mut hello = session_token(&owner.resume_token);
    hello.server_password = "test-secret".to_owned();
    let debug = format!("{hello:?}");
    assert!(!debug.contains(&owner.resume_token));
    assert!(!debug.contains("test-secret"));
}

#[tokio::test]
async fn open_registration_cannot_claim_the_first_membership() {
    let accounts = Accounts::new().await;
    {
        let mut db = accounts.pool.write().await;
        db::settings::set(&mut db, db::settings::REGISTRATION_MODE, "open")
            .await
            .unwrap();
    }
    assert!(matches!(
        accounts.attempt(&register("", "outsider"), 1).await,
        Err(auth::Error::InvalidInvite)
    ));
    assert_eq!(user_count(&accounts).await, 0);
    let owner = accounts.register(&accounts.code, "founder").await;
    assert!(owner.permissions.contains(Permissions::ADMINISTRATOR));
    let visitor = accounts.register("", "visitor").await;
    assert!(!visitor.permissions.contains(Permissions::MANAGE_SERVER));
}

/// The password check is slow and memory-hard, and only two run at a time. A
/// credential that cannot sign in must not start one. The stored value here is
/// no verifier, so a check that starts fails with `PasswordService`.
#[tokio::test]
async fn a_credential_that_cannot_sign_in_never_starts_a_password_check() {
    let accounts = Accounts::new().await;
    let owner = accounts.register(&accounts.code, "ada").await;
    let member = common::sign(login("ada"), common::NO_SERVER, &common::DIRECT);
    {
        let mut db = accounts.pool.write().await;
        db::settings::set(&mut db, db::settings::REGISTRATION_MODE, "open")
            .await
            .unwrap();
        db::settings::set(&mut db, "server_password", "not a verifier")
            .await
            .unwrap();
    }
    let guess = |mut hello: v1::Hello| {
        hello.server_password = "guess".to_owned();
        hello
    };
    let direct = async |hello: v1::Hello, from| {
        common::direct(&accounts.auth, &guess(hello), peer(from), &common::DIRECT)
            .await
            .unwrap_err()
    };

    let unknown = accounts.auth.hello(&guess(session_token("unknown"))).await;
    assert!(
        matches!(unknown, Err(auth::Error::Unauthenticated)),
        "{unknown:?}"
    );
    let stranger = common::sign_in_only(login("eve"), common::NO_SERVER, &common::DIRECT);
    let error = direct(stranger, 1).await;
    assert!(matches!(error, auth::Error::InvalidProfile), "{error:?}");
    // Signed for another connection.
    let replayed = common::sign(login("ada"), common::NO_SERVER, &[1; 32]);
    let error = direct(replayed, 1).await;
    assert!(matches!(error, auth::Error::InvalidProfile), "{error:?}");

    // Everyone who may sign in still has to pass the check.
    let resumed = accounts
        .auth
        .hello(&guess(session_token(&owner.resume_token)))
        .await;
    assert!(
        matches!(resumed, Err(auth::Error::PasswordService)),
        "{resumed:?}"
    );
    let error = direct(member.clone(), 2).await;
    assert!(matches!(error, auth::Error::PasswordService), "{error:?}");
    let newcomer = common::sign(register("", "bea"), common::NO_SERVER, &common::DIRECT);
    let error = direct(newcomer, 2).await;
    assert!(matches!(error, auth::Error::PasswordService), "{error:?}");
    let missing = accounts
        .auth
        .hello(&session_token(&owner.resume_token))
        .await;
    assert!(
        matches!(missing, Err(auth::Error::ServerPasswordRequired)),
        "{missing:?}"
    );

    // A removed device and an ended session are turned away before it too.
    let device = auth::list_profile_devices(&accounts.pool, "ada")
        .await
        .unwrap()
        .remove(0);
    auth::revoke_profile_device(&accounts.pool, "ada", device.id)
        .await
        .unwrap();
    let error = direct(member.clone(), 3).await;
    assert!(matches!(error, auth::Error::InvalidProfile), "{error:?}");
    expire_sessions(&accounts).await;
    let ended = accounts
        .auth
        .hello(&guess(session_token(&owner.resume_token)))
        .await;
    assert!(
        matches!(ended, Err(auth::Error::Unauthenticated)),
        "{ended:?}"
    );
    assert_eq!(user_count(&accounts).await, 1);
}
