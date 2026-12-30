//! The database's file name, and the change from its old one.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use sqlx::{
    Connection, SqliteConnection,
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
};

use super::Error;

/// Name of the database inside a data directory.
pub const FILE: &str = "sideband.db";
/// Its name up to 0.1.4-alpha.10.
const OLD: &str = "socialspeak.db";

/// The database of a data directory, under whichever name it has now. For
/// commands that must not change anything.
pub fn find(data_dir: &Path) -> Result<PathBuf, Error> {
    let (new, old) = (data_dir.join(FILE), data_dir.join(OLD));
    match (new.try_exists()?, old.try_exists()?) {
        (true, true) => Err(Error::TwoDatabases(data_dir.to_path_buf())),
        (false, true) => Ok(old),
        _ => Ok(new),
    }
}

/// Renames a database that still has the old name.
///
/// Recent writes can be in the `-wal` file beside it, and that is found by
/// name. Leaving WAL mode merges it and removes it, which `SQLite` only allows
/// while no other process has the database open. One rename is then enough.
pub(super) async fn rename_old(data_dir: &Path) -> Result<(), Error> {
    let found = find(data_dir)?;
    if !found.ends_with(OLD) {
        return Ok(());
    }
    let options = SqliteConnectOptions::new()
        .filename(&found)
        .create_if_missing(false)
        .journal_mode(SqliteJournalMode::Delete)
        .busy_timeout(Duration::from_secs(2));
    let conn = SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| match &error {
            // SQLITE_BUSY, with any extended code.
            sqlx::Error::Database(source)
                if source
                    .code()
                    .and_then(|code| code.parse::<i32>().ok())
                    .is_some_and(|code| code & 0xff == 5) =>
            {
                Error::RenameBusy
            }
            _ => Error::Sqlx(error),
        })?;
    conn.close().await?;
    std::fs::rename(&found, data_dir.join(FILE))?;
    tracing::info!("the database is now called {FILE}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Pool, settings};

    async fn name(pool: &Pool) -> String {
        let mut conn = pool.write().await;
        settings::get(&mut conn, settings::NAME)
            .await
            .unwrap()
            .unwrap()
            .value
    }

    async fn rename_server(pool: &Pool, name: &str) {
        let mut conn = pool.write().await;
        settings::set(&mut conn, settings::NAME, name)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn an_old_database_gets_its_new_name_with_the_writes_still_in_its_wal() {
        // Copied while open, as after a crash: the rename is only in the WAL.
        let source = tempfile::tempdir().unwrap();
        let running = Pool::open(source.path().join(OLD)).await.unwrap();
        running.checkpoint().await.unwrap();
        rename_server(&running, "Friends").await;
        let data = tempfile::tempdir().unwrap();
        for suffix in ["", "-wal"] {
            let file = format!("{OLD}{suffix}");
            std::fs::copy(source.path().join(&file), data.path().join(&file)).unwrap();
        }
        assert!(
            data.path()
                .join(format!("{OLD}-wal"))
                .metadata()
                .unwrap()
                .len()
                > 0
        );
        assert_eq!(find(data.path()).unwrap(), data.path().join(OLD));

        let pool = Pool::open_in(data.path()).await.unwrap();
        assert_eq!(name(&pool).await, "Friends");
        for suffix in ["", "-wal", "-shm"] {
            assert!(!data.path().join(format!("{OLD}{suffix}")).exists());
        }
        assert_eq!(find(data.path()).unwrap(), data.path().join(FILE));
    }

    #[tokio::test]
    async fn a_database_in_use_keeps_its_old_name() {
        let data = tempfile::tempdir().unwrap();
        let running = Pool::open(data.path().join(OLD)).await.unwrap();
        let refused = Pool::open_in(data.path()).await.err().unwrap();
        assert!(matches!(refused, Error::RenameBusy), "{refused}");
        assert!(!data.path().join(FILE).exists());
        rename_server(&running, "Friends").await;
        drop(running);
        // Dropped connections close on their own threads.
        let pool = loop {
            match Pool::open_in(data.path()).await {
                Err(Error::RenameBusy) => {}
                other => break other.unwrap(),
            }
        };
        assert_eq!(name(&pool).await, "Friends");
    }

    #[tokio::test]
    async fn two_databases_are_refused_and_both_stay() {
        let data = tempfile::tempdir().unwrap();
        drop(Pool::open(data.path().join(OLD)).await.unwrap());
        drop(Pool::open(data.path().join(FILE)).await.unwrap());
        assert!(matches!(
            Pool::open_in(data.path()).await.err(),
            Some(Error::TwoDatabases(_))
        ));
        assert!(matches!(find(data.path()), Err(Error::TwoDatabases(_))));
        assert!(data.path().join(OLD).exists() && data.path().join(FILE).exists());
    }

    #[tokio::test]
    async fn a_new_server_starts_with_the_new_name() {
        let data = tempfile::tempdir().unwrap();
        Pool::open_in(&data.path().join("fresh")).await.unwrap();
        assert!(data.path().join("fresh").join(FILE).exists());
    }
}
