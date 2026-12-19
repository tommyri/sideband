//! Profile registration, sign-in, sessions, and the one-time owner invite.
//!
//! Every human member signs in with a profile device key ([`profile`]). Bots
//! use bot tokens. The owner code is a `server_settings` row because an `invites` row cannot
//! exist before the first user (`created_by` is required).

mod limiter;
mod live;
mod profile;
pub(crate) mod server_password;
mod token;

pub use live::{CLOSE_SIGNED_OUT, Sessions, list_sessions, revoke_sessions};
pub use profile::{
    DeviceRemoval, MemberDevice, ProfileDevice, list_profile_devices, member_devices,
    remove_member_device, revoke_profile_device,
};

/// The connection a session command arrived on. `bot` when `user` is a bot
/// account, whose `session` is a bot token row.
pub(crate) const fn sessions_caller(user: Id, session: Id, conn: Id, bot: bool) -> live::Caller {
    live::Caller {
        user,
        session,
        conn,
        bot,
    }
}

use std::{net::IpAddr, sync::Arc, time::Duration};

use ss_core::{Id, Permissions, Timestamp, UserKind};
use ss_proto::v1::{self, ErrorCode};

use crate::db::{
    self, ADMIN_ROLE_ID, NewSession, NewUser, invites, roles, sessions, settings, users,
};

/// `server_settings` key for the unused owner bootstrap code.
pub const OWNER_INVITE: &str = "owner_invite";

/// Longest accepted username, in bytes. Usernames are ASCII.
const MAX_USERNAME_BYTES: usize = 32;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Idle lifetime: a token unused for 90 days stops working. Each use pushes
/// expiry forward again, up to [`SESSION_MAX_AGE_MS`].
pub const SESSION_IDLE_MS: i64 = 90 * DAY_MS;
/// Absolute lifetime: 180 days after sign-in the token stops working however
/// often it is used, and the device signs in with its profile again.
pub const SESSION_MAX_AGE_MS: i64 = 180 * DAY_MS;
/// A token used again within this long is not re-stamped.
const SEEN_EVERY_MS: i64 = 60 * 1000;

/// A failure a `Hello` handler can turn into a control-stream error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The verified client must answer a password challenge.
    #[error("server password required")]
    ServerPasswordRequired,
    /// A password was supplied but did not match.
    #[error("server password incorrect")]
    ServerPasswordInvalid,
    /// Admission settings changed while checking the connection.
    #[error("server access changed, check the server again")]
    ConflictPolicy,
    /// A worker or stored verifier failed.
    #[error("cannot check server password")]
    PasswordService,
    /// The token is unknown, revoked or expired, or its account is gone.
    #[error("sign-in is no longer valid")]
    Unauthenticated,
    /// The supplied profile credential does not authorize this device.
    #[error("this device is not authorized to sign in with this profile")]
    InvalidProfile,
    /// The account exists and the credential matched, but it cannot sign in.
    #[error("account disabled")]
    Disabled,
    /// An active ban. The message includes the expiry timestamp when there is one.
    #[error("{message}")]
    Banned {
        /// Text placed on the wire. The proto `Error` has no expiry field.
        message: String,
    },
    /// This address used its sign-in and registration attempts.
    #[error("too many sign-in attempts")]
    RateLimited {
        /// How long until the next attempt is allowed.
        retry_after: Duration,
    },
    /// The invite is missing, revoked, expired, or already used up.
    #[error("invite is not valid")]
    InvalidInvite,
    /// The username is already taken.
    #[error("username is not available")]
    Conflict,
    /// The username failed a format rule.
    #[error("{0}")]
    Invalid(&'static str),
    /// An operator command named an unknown username.
    #[error("user not found")]
    NotFound,
    /// `invite create --owner` was used while a member exists.
    #[error("an owner is already registered")]
    OwnerExists,
    /// SQLite failed.
    #[error(transparent)]
    Database(#[from] db::Error),
    /// The operating system random source failed.
    #[error("randomness failed")]
    Random,
}

impl Error {
    /// Protocol code for this failure.
    pub(crate) fn code(&self) -> ErrorCode {
        match self {
            Self::Unauthenticated | Self::InvalidProfile | Self::Disabled => {
                ErrorCode::Unauthenticated
            }
            Self::ServerPasswordRequired => ErrorCode::ServerPasswordRequired,
            Self::ServerPasswordInvalid => ErrorCode::ServerPasswordInvalid,
            Self::Banned { .. } => ErrorCode::Banned,
            Self::RateLimited { .. } => ErrorCode::RateLimited,
            Self::InvalidInvite | Self::Invalid(_) => ErrorCode::Invalid,
            Self::Conflict | Self::ConflictPolicy => ErrorCode::Conflict,
            Self::NotFound => ErrorCode::NotFound,
            Self::OwnerExists | Self::Database(_) | Self::Random | Self::PasswordService => {
                ErrorCode::Internal
            }
        }
    }

    /// How long a rate-limited caller should wait. `None` for other failures.
    pub(crate) fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::RateLimited { retry_after } => Some(*retry_after),
            _ => None,
        }
    }

    /// Message safe to send to the peer. Database details stay in logs.
    pub(crate) fn wire_message(&self) -> String {
        match self {
            Self::Database(_) | Self::Random => "internal error".to_owned(),
            other => other.to_string(),
        }
    }
}

/// An account that just passed `Hello`, plus the token to send in `Welcome`.
/// `Debug` redacts the token.
#[derive(Clone, PartialEq, Eq)]
pub struct Authenticated {
    /// Account row.
    pub user: db::User,
    /// Plaintext session token. A profile sign-in mints a new one. Token reuse echoes it.
    pub resume_token: String,
    /// The `sessions` row the token belongs to.
    pub session_id: Id,
    /// OR of the user's roles and `@everyone` at Hello.
    ///
    /// Channel checks use [`crate::perms`]. This value is not refreshed when
    /// a role changes.
    pub permissions: Permissions,
    /// Whether the credential was a bot token. `session_id` is then the
    /// `bot_tokens` row and `resume_token` echoes the bot token.
    pub bot: bool,
}

impl std::fmt::Debug for Authenticated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Authenticated")
            .field("user", &self.user)
            .field("resume_token", &db::REDACTED)
            .field("session_id", &self.session_id)
            .field("permissions", &self.permissions)
            .field("bot", &self.bot)
            .finish()
    }
}

/// Profile sign-in, registration, and session lookup for one process.
pub struct Auth {
    pool: Arc<db::Pool>,
    limiter: limiter::SignInLimiter,
    pub(crate) sessions: Arc<Sessions>,
}

enum Access<'a> {
    Connection(server_password::Admission),
    Http(&'a str),
}

impl Access<'_> {
    async fn check(
        &self,
        conn: &mut sqlx::SqliteConnection,
        live: &Sessions,
        session: Id,
    ) -> Result<(), Error> {
        match self {
            Self::Connection(verified) => verified.recheck(conn).await,
            Self::Http(grant) => {
                if settings::get(conn, settings::SERVER_PASSWORD)
                    .await?
                    .is_some()
                    && !live.permits_http(session, grant)
                {
                    return Err(Error::Unauthenticated);
                }
                Ok(())
            }
        }
    }
}

impl Auth {
    /// Limiter state starts empty. `pool` is shared with the rest of the server.
    pub fn new(pool: Arc<db::Pool>) -> Self {
        Self {
            limiter: limiter::SignInLimiter::new(),
            sessions: Arc::new(Sessions::new(Arc::clone(&pool))),
            pool,
        }
    }

    /// Handles a `Hello` that carries a session or bot token. Profile
    /// credentials need the connection's TLS exporter and go through
    /// [`Auth::profile_hello`].
    pub async fn hello(&self, hello: &v1::Hello) -> Result<Authenticated, Error> {
        match hello.auth.as_ref() {
            Some(v1::hello::Auth::SessionToken(token) | v1::hello::Auth::ResumeToken(token)) => {
                let admission =
                    server_password::Admission::verify(&self.pool, &hello.server_password).await?;
                self.resume(token, Access::Connection(admission)).await
            }
            Some(v1::hello::Auth::BotToken(token)) => self.authenticate_bot(token).await,
            Some(v1::hello::Auth::Profile(_) | v1::hello::Auth::RecoverProfile(_)) => {
                Err(Error::InvalidProfile)
            } // Requires the TLS exporter.
            None => Err(Error::Invalid("missing credentials")),
        }
    }

    /// Resolves a bot token: the live `bot_tokens` row and its active bot
    /// account. Never a session token, and a session token never matches.
    pub async fn authenticate_bot(&self, token: &str) -> Result<Authenticated, Error> {
        if token.is_empty() || token.len() > 512 {
            return Err(Error::Unauthenticated);
        }
        let digest = token::hash(token);
        let mut conn = self.pool.read().await?;
        let Some(row) = db::bots::live_by_hash(&mut conn, &digest).await? else {
            return Err(Error::Unauthenticated);
        };
        let user = load_active(&mut conn, row.bot_id).await?;
        if user.kind != UserKind::Bot {
            return Err(Error::Unauthenticated);
        }
        let permissions = permissions_for(&mut conn, user.id).await?;
        Ok(Authenticated {
            user,
            resume_token: token.to_owned(),
            session_id: row.id,
            permissions,
            bot: true,
        })
    }

    /// Resolves a bearer session token and slides its expiry, at most once a
    /// minute.
    pub async fn authenticate_bearer(&self, token: &str) -> Result<Authenticated, Error> {
        let (token, grant) = token.split_once('.').unwrap_or((token, ""));
        self.resume(token, Access::Http(grant)).await
    }

    /// Whether bot token row `token` is still live for `bot`, and the bot may
    /// still sign in (not disabled or banned).
    pub(crate) async fn bot_token_live(&self, token: Id, bot: Id) -> Result<bool, Error> {
        let mut conn = self.pool.read().await?;
        let live = db::bots::get(&mut conn, token)
            .await?
            .is_some_and(|row| row.revoked_at.is_none() && row.bot_id == bot);
        if !live {
            return Ok(false);
        }
        match load_active(&mut conn, bot).await {
            Ok(_) => Ok(true),
            Err(Error::Unauthenticated | Error::Disabled | Error::Banned { .. }) => Ok(false),
            Err(other) => Err(other),
        }
    }

    /// The membership's recovery-grant generation for a profile session.
    /// A lookup failure omits it: the client keeps its last known value.
    pub(crate) async fn profile_grant_generation(&self, session: Id) -> Option<u64> {
        profile::profile_grant_generation(&self.pool, session)
            .await
            .ok()
            .flatten()
    }

    fn limit(&self, peer: IpAddr) -> Result<(), Error> {
        self.limiter
            .check(peer)
            .map_err(|retry_after| Error::RateLimited { retry_after })
    }

    async fn resume(&self, token: &str, access: Access<'_>) -> Result<Authenticated, Error> {
        if token.is_empty() || token.len() > 512 {
            return Err(Error::Unauthenticated);
        }
        let digest = token::hash(token);
        // Look the token up on a read connection first. An unknown token must
        // not queue behind (or hold up) the single SQLite writer.
        let session = {
            let mut conn = self.pool.read().await?;
            sessions::get_by_token_hash(&mut conn, &digest)
                .await?
                .ok_or(Error::Unauthenticated)?
        };
        let now = Timestamp::now();
        if !session_alive(&session, now) {
            return Err(Error::Unauthenticated);
        }
        // A token seen in the last minute keeps its stamp and expiry, so
        // HTTP requests and reconnects do not queue on the single writer.
        if now
            .as_millis()
            .saturating_sub(session.last_seen_at.as_millis())
            < SEEN_EVERY_MS
        {
            let mut conn = self.pool.read().await?;
            let user = load_person(&mut conn, session.user_id).await?;
            let permissions = permissions_for(&mut conn, user.id).await?;
            access.check(&mut conn, &self.sessions, session.id).await?;
            return Ok(Authenticated {
                user,
                resume_token: token.to_owned(),
                session_id: session.id,
                permissions,
                bot: false,
            });
        }
        let mut conn = self.pool.write().await;
        let user = load_person(&mut conn, session.user_id).await?;
        access.check(&mut conn, &self.sessions, session.id).await?;
        // A revoke may have run between the read and this write.
        sessions::slide(&mut conn, session.id, now, expiry(session.created_at, now))
            .await
            .map_err(|error| match error {
                db::Error::NotFound => Error::Unauthenticated,
                other => other.into(),
            })?;
        let permissions = permissions_for(&mut conn, user.id).await?;
        Ok(Authenticated {
            user,
            resume_token: token.to_owned(),
            session_id: session.id,
            permissions,
            bot: false,
        })
    }
}

// The local name, invite and role policy for a new member.
async fn insert_member(
    conn: &mut sqlx::SqliteConnection,
    username: &str,
    invite_code: &str,
) -> Result<db::User, Error> {
    let owner = admit_member(conn, invite_code).await?;
    ensure_distinct(conn, username).await?;
    let user = users::insert(
        conn,
        NewUser {
            id: Id::generate(),
            username: username.to_owned(),
            display_name: username.to_owned(),
            kind: UserKind::User,
        },
    )
    .await
    .map_err(|error| match error {
        db::Error::Conflict => Error::Conflict,
        other => other.into(),
    })?;
    if owner {
        roles::assign(conn, user.id, ADMIN_ROLE_ID).await?;
    }
    Ok(user)
}

async fn issue_session(
    conn: &mut sqlx::SqliteConnection,
    user: db::User,
    device_name: String,
) -> Result<Authenticated, Error> {
    let issued = token::issue()?;
    let now = Timestamp::now();
    let session = sessions::insert(
        conn,
        NewSession {
            id: Id::generate(),
            user_id: user.id,
            token_hash: issued.hash,
            device_name,
            expires_at: Some(expiry(now, now)),
        },
    )
    .await?;
    let permissions = permissions_for(conn, user.id).await?;
    Ok(Authenticated {
        user,
        resume_token: issued.token.to_string(),
        session_id: session.id,
        permissions,
        bot: false,
    })
}

/// Prints or reuses the owner code when the database has no member: no human
/// account that has not been deleted. Bots and deleted accounts do not count,
/// so a server whose only owner was removed can be claimed again.
///
/// A leftover code is deleted once a member exists, so it cannot grant `Admin`
/// to a later registration.
pub async fn ensure_owner_invite(pool: &db::Pool) -> Result<Option<String>, Error> {
    let mut conn = pool.write().await;
    if users::count_members(&mut conn).await? > 0 {
        if settings::get(&mut conn, OWNER_INVITE).await?.is_some() {
            settings::delete(&mut conn, OWNER_INVITE).await?;
        }
        return Ok(None);
    }
    if let Some(setting) = settings::get(&mut conn, OWNER_INVITE).await? {
        return Ok(Some(setting.value));
    }
    let code = token::owner_code()?;
    settings::set(&mut conn, OWNER_INVITE, &code).await?;
    Ok(Some(code))
}

/// Replaces the owner code. Fails once a member exists.
pub async fn create_owner_invite(pool: &db::Pool) -> Result<String, Error> {
    let code = token::owner_code()?;
    let mut conn = pool.write().await;
    if users::count_members(&mut conn).await? > 0 {
        return Err(Error::OwnerExists);
    }
    settings::set(&mut conn, OWNER_INVITE, &code).await?;
    Ok(code)
}

/// A new bot token: 32 random bytes, base64url, and its stored digest.
pub(crate) fn bot_token() -> Result<(zeroize::Zeroizing<String>, String), Error> {
    let issued = token::issue()?;
    Ok((issued.token, issued.hash))
}

/// Validates a bot's username with the rules a member's name follows,
/// including the look-alike check against every existing account.
pub(crate) async fn check_bot_username(
    conn: &mut sqlx::SqliteConnection,
    username: &str,
) -> Result<(), Error> {
    validate_username(username)?;
    ensure_distinct(conn, username).await
}

/// A new unguessable invite or webhook token.
pub(crate) fn invite_code() -> Result<String, Error> {
    token::owner_code()
}

/// Hex SHA-256 of a webhook token. The plaintext is not stored.
pub(crate) fn hash_token(token: &str) -> String {
    token::hash(token)
}

/// Called inside the enrollment transaction. An invalid name or failed device
/// enrollment rolls back any invitation consumption. Returns ownership only
/// for the private first-member code, including on a previously Open server.
async fn admit_member(conn: &mut sqlx::SqliteConnection, code: &str) -> Result<bool, Error> {
    let mode = settings::get(conn, settings::REGISTRATION_MODE).await?;
    let mode = mode
        .as_ref()
        .map_or("invite", |setting| setting.value.as_str());
    if !matches!(mode, "invite" | "open") {
        return Err(Error::InvalidInvite);
    }
    if users::count_members(conn).await? == 0 {
        return if !code.is_empty() && settings::take(conn, OWNER_INVITE, code).await? {
            Ok(true)
        } else {
            Err(Error::InvalidInvite)
        };
    }
    // An invitation link on Open is only an address shortcut.
    if mode == "open" {
        return Ok(false);
    }
    let invite = invites::get_by_code(conn, code)
        .await?
        .ok_or(Error::InvalidInvite)?;
    if !invites::consume(conn, invite.id, Timestamp::now()).await? {
        return Err(Error::InvalidInvite);
    }
    Ok(false)
}

async fn load_active(conn: &mut sqlx::SqliteConnection, user_id: Id) -> Result<db::User, Error> {
    let user = users::get(conn, user_id)
        .await?
        .ok_or(Error::Unauthenticated)?;
    if user.disabled_at.is_some() {
        return Err(Error::Disabled);
    }
    if let Some(ban) = db::bans::active_for_user(conn, user.id, Timestamp::now()).await? {
        return Err(banned(ban.expires_at));
    }
    Ok(user)
}

/// [`load_active`], for a session token: a bot account never has one, and a
/// row naming one is refused rather than trusted.
pub(crate) async fn load_person(
    conn: &mut sqlx::SqliteConnection,
    user_id: Id,
) -> Result<db::User, Error> {
    let user = load_active(conn, user_id).await?;
    if user.kind == UserKind::Bot {
        return Err(Error::Unauthenticated);
    }
    Ok(user)
}

async fn permissions_for(
    conn: &mut sqlx::SqliteConnection,
    user_id: Id,
) -> Result<Permissions, Error> {
    let roles = roles::roles_for_user(conn, user_id).await?;
    let mut permissions = Permissions::EVERYONE;
    for role in roles {
        permissions |= role.permissions;
    }
    Ok(permissions)
}

fn banned(expires_at: Option<Timestamp>) -> Error {
    let message = match expires_at {
        Some(expires) => format!("banned until {}", expires.as_millis()),
        None => "banned".to_owned(),
    };
    Error::Banned { message }
}

/// Next expiry for a session created at `created` and used at `now`: the
/// idle lifetime from now, never past the absolute lifetime.
const fn expiry(created: Timestamp, now: Timestamp) -> Timestamp {
    let idle = now.as_millis().saturating_add(SESSION_IDLE_MS);
    let absolute = created.as_millis().saturating_add(SESSION_MAX_AGE_MS);
    Timestamp::from_millis(if idle < absolute { idle } else { absolute })
}

/// Whether `session` may still authenticate at `now`. Both limits are checked,
/// so a row written before the absolute lifetime existed is still capped.
pub(crate) fn session_alive(session: &db::Session, now: Timestamp) -> bool {
    let idle_ok = session.expires_at.is_none_or(|expires| expires > now);
    let age_ok = session
        .created_at
        .as_millis()
        .saturating_add(SESSION_MAX_AGE_MS)
        > now.as_millis();
    idle_ok && age_ok
}

/// Rejects a username that reads like an existing one, such as `rnike` next
/// to `mike` or `adm1n` next to `admin`. Exact (case-insensitive) duplicates
/// are left to the `UNIQUE COLLATE NOCASE` index.
async fn ensure_distinct(conn: &mut sqlx::SqliteConnection, username: &str) -> Result<(), Error> {
    let wanted = username_skeleton(username);
    let taken = users::list(conn)
        .await?
        .iter()
        .any(|user| username_skeleton(&user.username) == wanted);
    if taken { Err(Error::Conflict) } else { Ok(()) }
}

/// Folds ASCII look-alikes so confusable usernames compare equal.
///
/// Usernames are restricted to `a-z 0-9 _ .`, so NFC normalization is the
/// identity on every accepted name and only these ASCII confusables remain:
/// `rn`/`m`, `vv`/`w`, `cl`/`d`, `0`/`o`, `1`/`i`/`l`, and `_`/`.`.
#[must_use]
pub fn username_skeleton(username: &str) -> String {
    let lower = username.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let folded_pair = match bytes.get(index..index.saturating_add(2)) {
            Some(b"rn") => Some('m'),
            Some(b"vv") => Some('w'),
            Some(b"cl") => Some('d'),
            _ => None,
        };
        if let Some(folded) = folded_pair {
            out.push(folded);
            index = index.saturating_add(2);
            continue;
        }
        out.push(match byte {
            b'0' => 'o',
            b'1' | b'i' => 'l',
            b'_' => '.',
            other => char::from(other),
        });
        index = index.saturating_add(1);
    }
    out
}

fn validate_username(username: &str) -> Result<(), Error> {
    let length = username.chars().count();
    let charset = username.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'.')
    });
    if (3..=MAX_USERNAME_BYTES).contains(&length) && charset {
        Ok(())
    } else {
        Err(Error::Invalid(
            "username must be 3-32 characters of a-z, 0-9, underscore, or dot",
        ))
    }
}

fn device_name(hello: &v1::Hello) -> String {
    let name = hello.client_name.trim();
    if name.is_empty() {
        "unknown".to_owned()
    } else {
        name.chars().take(64).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{username_skeleton, validate_username};

    #[test]
    fn confusable_usernames_share_a_skeleton() {
        for (left, right) in [
            ("mike", "rnike"),
            ("admin", "adm1n"),
            ("admin", "admln"),
            ("bob", "b0b"),
            ("wendy", "vvendy"),
            ("dave", "clave"),
            ("john.doe", "john_doe"),
            ("Alice", "alice"),
        ] {
            assert_eq!(
                username_skeleton(left),
                username_skeleton(right),
                "{left} {right}"
            );
        }
        for (left, right) in [("mike", "mika"), ("bob", "bobby"), ("ann", "anna")] {
            assert_ne!(
                username_skeleton(left),
                username_skeleton(right),
                "{left} {right}"
            );
        }
    }

    #[test]
    fn usernames_are_short_ascii() {
        assert!(validate_username("ada.l_33").is_ok());
        for bad in [
            "ab",
            "Ada",
            "ad a",
            "caf\u{e9}",
            "cafe\u{301}",
            &"a".repeat(33),
        ] {
            assert!(validate_username(bad).is_err(), "{bad:?}");
        }
    }
}
