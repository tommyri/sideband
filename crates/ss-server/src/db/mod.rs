//! SQLite schema, connection pool, and repository functions.
//!
//! [`Pool::open`] enables WAL, `synchronous=NORMAL`, foreign keys, and a 5
//! second busy timeout, then applies the embedded migrations. Writes go
//! through one connection. Reads use a separate pool.

pub(crate) mod apps;
pub mod attachments;
pub mod audit_log;
pub mod bans;
pub mod bots;
pub mod channels;
mod convert;
pub mod custom_emoji;
pub(crate) mod emoji_refs;
pub mod emoji_upgrade;
mod file;
pub mod invites;
pub mod link_previews;
pub mod messages;
pub mod model;
pub mod pins;
pub(crate) mod posting;
pub mod reactions;
pub mod read_states;
pub mod retention;
pub mod roles;
pub mod search;
pub mod sessions;
pub mod settings;
pub mod text_stats;
pub(crate) mod topics;
pub mod users;
pub(crate) mod waiting;
pub mod webhooks;

#[cfg(test)]
pub(crate) mod testing;

use std::{
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
    time::{Duration, Instant},
};

use sqlx::{
    Connection, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use ss_core::Timestamp;
use tokio::sync::Mutex;

pub use attachments::NewAttachment;
pub use audit_log::NewAuditEntry;
pub use bans::NewBan;
pub use bots::{BotToken, NewBotToken};
pub use channels::{ChannelUpdate, NewChannel};
pub use file::{FILE, find};
pub use invites::NewInvite;
pub use link_previews::NewLinkPreview;
pub use messages::NewMessage;
pub(crate) use model::REDACTED;
pub use model::{
    About, Attachment, AuditEntry, Ban, Channel, ChannelOverride, Invite, LinkPreview, Message,
    MessageLink, PreviewStatus, ReadState, Role, Session, Setting, User, Webhook,
};
pub use roles::{ADMIN_ROLE_ID, EVERYONE_ROLE_ID, NewRole, RoleUpdate};
pub use sessions::NewSession;
pub use settings::{DESCRIPTION, ICON, NAME, REGISTRATION_INVITE, REGISTRATION_MODE};
pub use users::{NewUser, UserProfile};
pub use webhooks::NewWebhook;

/// Failures from opening the database or running a repository function.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// SQLite reported a unique or primary-key collision.
    #[error("unique value already exists")]
    Conflict,
    /// A foreign key did not match a parent row.
    #[error("referenced row does not exist")]
    ForeignKey,
    /// The statement changed no rows.
    #[error("row not found")]
    NotFound,
    /// A stored value is outside the domain encoded by the schema.
    #[error("stored value is not valid: {0}")]
    Corrupt(&'static str),
    /// The database file is missing a migration from this binary.
    #[error("database has migrations that have not been applied")]
    PendingMigrations,
    /// Applied migrations do not match the SQL embedded in this binary.
    #[error("database migrations do not match the embedded set")]
    MigrationMismatch,
    /// Another process, such as a server that still runs, uses the database
    /// under its old name.
    #[error("the database is in use, and it has to be renamed once. Stop the server and try again")]
    RenameBusy,
    /// Both names exist, for example after restoring an old backup over a
    /// newer server. Neither can be chosen safely.
    #[error(
        "found both sideband.db and socialspeak.db in {0}. Move the one you don't want, and its -wal and -shm files, out of that folder"
    )]
    TwoDatabases(PathBuf),
    /// A domain value could not be decoded.
    #[error(transparent)]
    Data(#[from] ss_core::CoreError),
    /// The path could not be created.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// SQLite or the migration runner failed.
    #[error(transparent)]
    Sqlx(sqlx::Error),
    /// `sqlx::migrate!` failed while applying SQL.
    #[error(transparent)]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

/// One write connection plus a read pool for `path`.
pub struct Pool {
    path: PathBuf,
    write: Mutex<sqlx::SqliteConnection>,
    read: SqlitePool,
    clock: RwLock<Box<dyn Fn() -> Timestamp + Send + Sync>>,
}

impl Pool {
    /// Opens the database of a data directory, and gives one from before the
    /// rename its new name first.
    pub async fn open_in(data_dir: &Path) -> Result<Self, Error> {
        file::rename_old(data_dir).await?;
        Self::open(data_dir.join(FILE)).await
    }

    /// Creates the parent directory, opens `path`, and applies migrations.
    ///
    /// A second open of the same file applies nothing. The write guard is the
    /// only connection repository writes should use. Do not call [`Self::write`]
    /// again while that guard is held on the same task.
    pub async fn open(path: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let mut write = sqlx::SqliteConnection::connect_with(&options(&path, true)).await?;
        // Empty upgraded servers still need an explicit choice before expiry.
        // Neither the upload count nor the presence of a config file tells us
        // whether this is the first initialization of a database.
        let fresh: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'server_settings')",
        )
        .fetch_one(&mut write)
        .await?;
        migrator().run(&mut write).await?;
        if fresh {
            let mut tx = write.begin().await?;
            retention::seed(&mut tx).await?;
            roles::seed(&mut tx).await?;
            tx.commit().await?;
        }
        emoji_upgrade::complete(&mut write).await?;
        if let Some(count) = sqlx::query_scalar::<_, String>(
            "SELECT value FROM server_settings WHERE key = 'migration.invites_plaintext_invalidated'",
        )
        .fetch_optional(&mut write)
        .await?
        {
            tracing::warn!(
                invalidated_invites = %count,
                "invalidated legacy plaintext invite codes during migration"
            );
            sqlx::query(
                "DELETE FROM server_settings WHERE key = 'migration.invites_plaintext_invalidated'",
            )
            .execute(&mut write)
            .await?;
        }
        let read = SqlitePoolOptions::new()
            .max_connections(4)
            .min_connections(0)
            .connect_with(options(&path, true))
            .await?;
        Ok(Self {
            path,
            write: Mutex::new(write),
            read,
            clock: RwLock::new(Box::new(Timestamp::now)),
        })
    }

    /// The database file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The time a message is saved at. Read it with the writer held.
    pub(crate) fn now(&self) -> Timestamp {
        self.clock.read().unwrap_or_else(PoisonError::into_inner)()
    }

    /// Replaces the clock that dates new messages, for tests.
    pub fn set_clock(&self, clock: impl Fn() -> Timestamp + Send + Sync + 'static) {
        *self.clock.write().unwrap_or_else(PoisonError::into_inner) = Box::new(clock);
    }

    /// The single writer. Hold it only around the repository calls it serves.
    ///
    /// Dropping the guard records how long it was held.
    pub async fn write(&self) -> WriteGuard<'_> {
        WriteGuard {
            started: Instant::now(),
            guard: self.write.lock().await,
        }
    }

    /// Truncates the WAL so a restart does not replay a partial commit.
    pub async fn checkpoint(&self) -> Result<(), Error> {
        let mut conn = self.write().await;
        db(sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&mut *conn)
            .await)?;
        Ok(())
    }

    /// A connection from the read pool.
    pub async fn read(&self) -> Result<sqlx::pool::PoolConnection<sqlx::Sqlite>, Error> {
        self.read.acquire().await.map_err(Error::from)
    }
}

/// Succeeds when every embedded migration is already applied with the same checksum.
///
/// Does not create the file and does not apply SQL.
pub async fn check(path: &Path) -> Result<(), Error> {
    if !path.is_file() {
        return Err(Error::PendingMigrations);
    }
    let mut conn = sqlx::SqliteConnection::connect_with(&options(path, false)).await?;
    let present: i64 = db(sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(&mut conn)
    .await)?;
    if present == 0 {
        return Err(Error::PendingMigrations);
    }
    let applied: Vec<AppliedMigration> = db(sqlx::query_as(
        "SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(&mut conn)
    .await)?;
    let migrations = migrator();
    let embedded: Vec<_> = migrations.iter().collect();
    if applied.len() != embedded.len() {
        let embedded_versions: Vec<i64> =
            embedded.iter().map(|migration| migration.version).collect();
        let applied_versions: Vec<i64> = applied.iter().map(|row| row.version).collect();
        if embedded_versions
            .iter()
            .any(|version| !applied_versions.contains(version))
        {
            return Err(Error::PendingMigrations);
        }
        return Err(Error::MigrationMismatch);
    }
    for migration in embedded {
        let Some(row) = applied.iter().find(|row| row.version == migration.version) else {
            return Err(Error::PendingMigrations);
        };
        if row.success == 0 || row.checksum.as_slice() != migration.checksum.as_ref() {
            return Err(Error::MigrationMismatch);
        }
    }
    if settings::get(&mut conn, "migration.emoji_ids")
        .await?
        .is_none_or(|s| s.value != "done")
    {
        return Err(Error::PendingMigrations);
    }
    Ok(())
}

/// Temporary migrated database. The directory is removed when this value drops.
#[cfg(test)]
pub struct TestPool {
    pool: Pool,
    _dir: tempfile::TempDir,
}

#[cfg(test)]
impl std::ops::Deref for TestPool {
    type Target = Pool;

    fn deref(&self) -> &Self::Target {
        &self.pool
    }
}

/// Opens a migrated database in a temporary directory.
#[cfg(test)]
pub async fn test_pool() -> Result<TestPool, Error> {
    let dir = tempfile::tempdir()?;
    let pool = Pool::open(dir.path().join(FILE)).await?;
    Ok(TestPool { pool, _dir: dir })
}

fn migrator() -> sqlx::migrate::Migrator {
    sqlx::migrate!("./migrations")
}

fn options(path: &Path, create: bool) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(create)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_millis(5_000))
}

/// Times one write transaction. The mutex unlocks after the histogram sample.
pub struct WriteGuard<'a> {
    started: Instant,
    guard: tokio::sync::MutexGuard<'a, sqlx::SqliteConnection>,
}

impl Drop for WriteGuard<'_> {
    fn drop(&mut self) {
        crate::observe::record_db(self.started.elapsed());
    }
}

impl Deref for WriteGuard<'_> {
    type Target = sqlx::SqliteConnection;

    fn deref(&self) -> &Self::Target {
        &self.guard
    }
}

impl DerefMut for WriteGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guard
    }
}

pub(crate) fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, Error> {
    result.map_err(map_sql)
}

fn map_sql(error: sqlx::Error) -> Error {
    if let Some(database) = error.as_database_error() {
        if database.is_unique_violation() {
            return Error::Conflict;
        }
        if database.is_foreign_key_violation() {
            return Error::ForeignKey;
        }
    }
    Error::Sqlx(error)
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        map_sql(error)
    }
}

#[derive(Debug, sqlx::FromRow)]
struct AppliedMigration {
    version: i64,
    checksum: Vec<u8>,
    success: i64,
}

#[cfg(test)]
mod tests {
    use super::{Error, Pool, check, test_pool};

    async fn pragma_i64(conn: &mut sqlx::SqliteConnection, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(conn).await.unwrap()
    }

    #[tokio::test]
    async fn open_sets_pragmas_migrates_seeds_and_is_idempotent() {
        let db = test_pool().await.unwrap();
        {
            let mut write = db.write().await;
            let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
                .fetch_one(&mut *write)
                .await
                .unwrap();
            assert_eq!(mode.to_ascii_lowercase(), "wal");
            assert_eq!(pragma_i64(&mut write, "PRAGMA synchronous").await, 1);
            assert_eq!(pragma_i64(&mut write, "PRAGMA foreign_keys").await, 1);
            assert_eq!(pragma_i64(&mut write, "PRAGMA busy_timeout").await, 5_000);
            let roles: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM roles")
                .fetch_one(&mut *write)
                .await
                .unwrap();
            assert_eq!(roles, 3);
        }
        let mut read = db.read().await.unwrap();
        assert_eq!(pragma_i64(&mut read, "PRAGMA foreign_keys").await, 1);
        assert_eq!(pragma_i64(&mut read, "PRAGMA busy_timeout").await, 5_000);
        drop(read);

        let again = Pool::open(db.path()).await.unwrap();
        let mut write = again.write().await;
        let roles: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM roles")
            .fetch_one(&mut *write)
            .await
            .unwrap();
        assert_eq!(roles, 3);
        check(db.path()).await.unwrap();
    }

    #[tokio::test]
    async fn username_migration_preserves_existing_members_and_lookup() {
        use sqlx::{Connection, SqliteConnection};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("upgrade.db");
        let mut old = SqliteConnection::connect_with(&super::options(&path, true))
            .await
            .unwrap();
        super::migrator().run_to(24, &mut old).await.unwrap();
        let id = super::testing::id(1);
        sqlx::query(
            "INSERT INTO users(id, username, display_name, kind, created_at)
                     VALUES(?, 'desk.mix_2', 'Desk Mix', 0, 0)",
        )
        .bind(id)
        .execute(&mut old)
        .await
        .unwrap();
        old.close().await.unwrap();

        let pool = Pool::open(&path).await.unwrap();
        let mut conn = pool.read().await.unwrap();
        let user = super::users::get_by_username(&mut conn, "DESK.MIX_2")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(user.id, id);
        assert_eq!(user.username, "desk.mix_2");
        assert_eq!(user.display_name, "Desk Mix");
    }

    /// The check on `channels.kind` changes in place (0036), with every row
    /// that points at a channel still there.
    #[tokio::test]
    async fn upgrading_lets_a_channel_stand_beside_an_app() {
        use super::{NewChannel, channels, testing};
        use sqlx::{Connection, SqliteConnection};
        use ss_core::ChannelKind;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("upgrade.db");
        let mut old = SqliteConnection::connect_with(&super::options(&path, true))
            .await
            .unwrap();
        super::migrator().run_to(35, &mut old).await.unwrap();
        let (user, channel) = (testing::id(1), testing::id(2));
        for sql in [
            "INSERT INTO users(id, username, display_name, kind, created_at) VALUES(?1, 'mina', 'Mina', 0, 0)",
            "INSERT INTO channels(id, kind, name, position, created_by, created_at) VALUES(?2, 1, 'general', 0, ?1, 0)",
            "INSERT INTO channel_members(channel_id, user_id) VALUES(?2, ?1)",
        ] {
            sqlx::query(sql)
                .bind(user)
                .bind(channel)
                .execute(&mut old)
                .await
                .unwrap();
        }
        old.close().await.unwrap();

        let pool = Pool::open(&path).await.unwrap();
        let mut conn = pool.write().await;
        assert_eq!(channels::members(&mut conn, channel).await.unwrap(), [user]);
        let new = NewChannel {
            id: testing::id(3),
            kind: ChannelKind::App,
            name: "Answers".into(),
            topic: None,
            parent_id: None,
            position: 0,
            voice_profile: None,
            voice_bitrate: None,
            user_limit: None,
            created_by: user,
        };
        channels::insert(&mut conn, new).await.unwrap();
        let unknown = sqlx::query("UPDATE channels SET kind = 6").execute(&mut *conn);
        assert!(unknown.await.is_err());
        let left = sqlx::query("UPDATE sqlite_schema SET sql = sql").execute(&mut *conn);
        assert!(left.await.is_err(), "the schema can still be written");
        let sound: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        assert_eq!(sound, "ok");
        drop(conn);
        check(&path).await.unwrap();
    }

    #[tokio::test]
    async fn upgrading_adds_room_appointments_without_changing_existing_authority() {
        use super::{NewRole, roles, testing};
        use sqlx::{Connection, SqliteConnection};
        use ss_core::Permissions;
        use std::sync::Arc;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("upgrade.db");
        let mut old = SqliteConnection::connect_with(&super::options(&path, true))
            .await
            .unwrap();
        super::migrator().run_to(11, &mut old).await.unwrap();
        // Before migration 15 a user row still needed a password hash.
        for n in [1, 2] {
            sqlx::query(
                "INSERT INTO users (id, username, display_name, password_hash, kind, created_at)
                 VALUES (?, ?, ?, 'hash', 0, 0)",
            )
            .bind(testing::id(n))
            .bind(format!("user{n}"))
            .bind(format!("User {n}"))
            .execute(&mut old)
            .await
            .unwrap();
        }
        let (manager, member) = (testing::id(1), testing::id(2));
        let room = testing::legacy_text_channel(&mut old, 3, member).await;
        let role = roles::insert(
            &mut old,
            NewRole {
                id: testing::id(4),
                name: "Channel managers".into(),
                color: None,
                permissions: Permissions::MANAGE_CHANNELS,
                position: 1,
            },
        )
        .await
        .unwrap();
        roles::assign(&mut old, manager, role.id).await.unwrap();
        old.close().await.unwrap();

        let pool = Arc::new(Pool::open(&path).await.unwrap());
        let mut reader = pool.read().await.unwrap();
        let channel = super::channels::get(&mut reader, room)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(channel.slow_mode_seconds, 0);
        drop(reader);
        let perms = crate::perms::PermissionService::open(pool).await.unwrap();
        assert!(!perms.holds(manager, None, Permissions::TIMEOUT_MEMBERS));
        assert!(perms.can_manage_room(manager, room));
        assert!(!perms.can_manage_room(member, room));
        assert!(!perms.holds(member, None, Permissions::CREATE_CHANNELS));
        assert_eq!(perms.room_admins(room), Vec::<ss_core::Id>::new());
    }

    /// A database at migration 14 holding a password account with a session,
    /// a role, a channel and a message, plus a profile member and a bot.
    async fn version_14_database(path: &std::path::Path) {
        use super::testing;
        use sqlx::{Connection, SqliteConnection};

        let mut old = SqliteConnection::connect_with(&super::options(path, true))
            .await
            .unwrap();
        super::migrator().run_to(14, &mut old).await.unwrap();
        // A password account, a profile member and a bot, as version 14 stored them.
        for (n, name, hash, kind) in [
            (
                1_u8,
                "ada",
                "$argon2id$v=19$m=19456,t=2,p=1$c2FsdA$aGFzaA",
                0,
            ),
            (2, "bea", "", 0),
            (3, "dice", "!bot", 1),
        ] {
            sqlx::query(
                "INSERT INTO users (id, username, display_name, password_hash, kind, created_at)
                 VALUES (?, ?, ?, ?, ?, 7)",
            )
            .bind(testing::id(n))
            .bind(name)
            .bind(name)
            .bind(hash)
            .bind(kind)
            .execute(&mut old)
            .await
            .unwrap();
        }
        let ada = testing::id(1);
        sqlx::query(
            "INSERT INTO sessions (id, user_id, token_hash, device_name, created_at, last_seen_at)
             VALUES (?, ?, 'digest', 'desk', 1, 1)",
        )
        .bind(testing::id(4))
        .bind(ada)
        .execute(&mut old)
        .await
        .unwrap();
        sqlx::query("INSERT INTO user_roles (user_id, role_id) VALUES (?, ?)")
            .bind(ada)
            .bind(super::ADMIN_ROLE_ID)
            .execute(&mut old)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO channels (id, kind, name, position, created_by, created_at)
             VALUES (?, 2, 'general', 0, ?, 1)",
        )
        .bind(testing::id(5))
        .bind(ada)
        .execute(&mut old)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO messages (id, channel_id, author_id, content, created_at)
             VALUES (?, ?, ?, 'hello', 1)",
        )
        .bind(testing::id(6))
        .bind(testing::id(5))
        .bind(ada)
        .execute(&mut old)
        .await
        .unwrap();
        old.close().await.unwrap();
    }

    #[tokio::test]
    async fn dropping_the_password_column_keeps_every_account_and_its_rows() {
        use super::{messages, testing, users};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("upgrade.db");
        version_14_database(&path).await;
        let ada = testing::id(1);
        let pool = Pool::open(&path).await.unwrap();
        check(&path).await.unwrap();
        let mut conn = pool.write().await;
        let columns: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info('users') ORDER BY cid")
                .fetch_all(&mut *conn)
                .await
                .unwrap();
        assert_eq!(
            columns,
            [
                "id",
                "username",
                "display_name",
                "avatar_attachment_id",
                "kind",
                "created_at",
                "disabled_at",
                "deleted_at",
                "username_key"
            ]
        );
        let accounts = users::list(&mut conn).await.unwrap();
        assert_eq!(
            accounts
                .iter()
                .map(|user| (user.username.as_str(), user.kind, user.deleted_at))
                .collect::<Vec<_>>(),
            [
                ("ada", ss_core::UserKind::User, None),
                ("bea", ss_core::UserKind::User, None),
                ("dice", ss_core::UserKind::Bot, None),
            ]
        );
        assert_eq!(users::count_members(&mut conn).await.unwrap(), 2);
        // Rows that reference the account still do, and no key dangles.
        let message = messages::get(&mut conn, testing::id(6))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(message.author_id, Some(ada));
        assert_eq!(
            super::sessions::list_for_user(&mut conn, ada)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            super::roles::roles_for_user(&mut conn, ada)
                .await
                .unwrap()
                .len(),
            1
        );
        let dangling = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&mut *conn)
            .await
            .unwrap();
        assert!(dangling.is_empty());
    }

    #[tokio::test]
    async fn check_rejects_a_missing_file_and_a_changed_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.db");
        assert!(matches!(
            check(&missing).await,
            Err(Error::PendingMigrations)
        ));

        let db = test_pool().await.unwrap();
        {
            let mut write = db.write().await;
            sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00'")
                .execute(&mut *write)
                .await
                .unwrap();
        }
        assert!(matches!(
            check(db.path()).await,
            Err(Error::MigrationMismatch)
        ));
    }
}
