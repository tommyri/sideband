//! `ss-server backup` through the real binary on disposable data directories:
//! what replaces the previous file, what never does, and what is reported.
//!
//! The tests wait for the binary without yielding, and the binary waits for
//! the attachment cleanup that `Store` runs in this process. The cleanup needs
//! a thread of its own to finish.

mod cli;

use ss_core::{Id, UserKind};
use ss_server::{connection::Server, db, storage::Store};
use std::{
    collections::BTreeMap,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
};

const PREVIOUS: &[u8] = b"the previous backup";

struct Site {
    data: tempfile::TempDir,
    /// A folder of its own, so a leftover file is easy to see.
    out: tempfile::TempDir,
    store: Store,
    member: Id,
}

impl Site {
    async fn open() -> Self {
        let data = tempfile::tempdir().unwrap();
        let pool = db::Pool::open(data.path().join("socialspeak.db"))
            .await
            .unwrap();
        let member = Id::generate();
        db::users::insert(
            &mut *pool.write().await,
            db::NewUser {
                id: member,
                username: "lea".into(),
                display_name: "Lea".into(),
                kind: UserKind::User,
            },
        )
        .await
        .unwrap();
        Self {
            data,
            out: tempfile::tempdir().unwrap(),
            store: Store::open(Arc::new(pool)).await.unwrap(),
            member,
        }
    }

    /// Saves an upload and returns its path relative to the data directory.
    async fn upload(&self, filename: &str, contents: &[u8]) -> String {
        let saved = self
            .store
            .save(self.member, filename, contents)
            .await
            .unwrap();
        let pool = db::Pool::open(self.data.path().join("socialspeak.db"))
            .await
            .unwrap();
        let mut conn = pool.read().await.unwrap();
        db::attachments::get(&mut conn, saved.id)
            .await
            .unwrap()
            .unwrap()
            .storage_path
    }

    fn blob(&self, stored: &str) -> PathBuf {
        self.data.path().join(stored)
    }

    fn target(&self) -> PathBuf {
        self.out.path().join("socialspeak.tar")
    }

    fn backup(&self, target: &Path) -> Output {
        cli::output(&mut backup(self.data.path(), target))
    }

    /// Every name in the target's folder.
    fn files(&self) -> Vec<String> {
        names(self.out.path())
    }
}

fn backup(data: &Path, target: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ss-server"));
    command
        .arg("backup")
        .arg(target)
        .arg("--data-dir")
        .arg(data);
    command
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn entries(tar: &Path) -> BTreeMap<String, Vec<u8>> {
    tar::Archive::new(std::fs::File::open(tar).unwrap())
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let name = entry.path().unwrap().to_str().unwrap().to_owned();
            (name, bytes)
        })
        .collect()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[track_caller]
fn succeeded(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_failed_run_keeps_the_previous_backup_and_leaves_nothing_behind() {
    let site = Site::open().await;
    site.upload("first.txt", b"first").await;
    let stored = site.upload("second.txt", b"second").await;
    // Not a regular file, so the run stops after the first attachment.
    std::fs::remove_file(site.blob(&stored)).unwrap();
    std::fs::create_dir(site.blob(&stored)).unwrap();
    std::fs::write(site.target(), PREVIOUS).unwrap();

    let output = site.backup(&site.target());
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(std::fs::read(site.target()).unwrap(), PREVIOUS);
    assert_eq!(site.files(), ["socialspeak.tar"]);
    assert!(stderr(&output).contains(&stored), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_backup_replaces_the_previous_one() {
    let site = Site::open().await;
    let stored = site.upload("first.txt", b"first").await;
    std::fs::write(site.target(), vec![7; 4 << 20]).unwrap();

    succeeded(&site.backup(&site.target()));
    let saved = entries(&site.target());
    assert_eq!(saved.len(), 2);
    assert!(saved["socialspeak.db"].starts_with(b"SQLite format 3\0"));
    assert_eq!(saved[&stored], b"first");

    let later = site.upload("second.txt", b"second").await;
    let output = site.backup(&site.target());
    succeeded(&output);
    assert_eq!(stderr(&output), "");
    assert_eq!(entries(&site.target())[&later], b"second");
    assert_eq!(site.files(), ["socialspeak.tar"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_missing_attachment_is_reported_and_the_rest_is_saved_and_restores() {
    let site = Site::open().await;
    let kept = site.upload("kept.txt", b"kept").await;
    let lost = site.upload("private-name.txt", b"lost").await;
    std::fs::remove_file(site.blob(&lost)).unwrap();
    std::fs::write(site.target(), PREVIOUS).unwrap();

    let output = site.backup(&site.target());
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(stderr(&output).contains(&lost), "{}", stderr(&output));
    assert!(!stderr(&output).contains(&kept), "{}", stderr(&output));
    assert!(stdout.contains("1 attachment file missing"), "{stdout}");
    for private in ["private-name", "lea", "Lea"] {
        assert!(!stderr(&output).contains(private));
        assert!(!stdout.contains(private));
    }
    let saved = entries(&site.target());
    assert_eq!(saved[&kept], b"kept");
    assert!(saved.contains_key("socialspeak.db") && !saved.contains_key(&lost));
    assert_eq!(site.files(), ["socialspeak.tar"]);

    let restored = tempfile::tempdir().unwrap();
    tar::Archive::new(std::fs::File::open(site.target()).unwrap())
        .unpack(restored.path())
        .unwrap();
    let pool = Arc::new(
        db::Pool::open(restored.path().join("socialspeak.db"))
            .await
            .unwrap(),
    );
    let server = Server::open(Arc::clone(&pool)).await.unwrap();
    assert_eq!(server.files().open_blob(&kept).await.unwrap().1, 4);
    // The download route answers this kind with 404.
    let error = server.files().open_blob(&lost).await.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    // Sharing the same bytes again puts the file back.
    server
        .files()
        .save(site.member, "again.txt", b"lost")
        .await
        .unwrap();
    let again = site.out.path().join("restored.tar");
    succeeded(&cli::output(&mut backup(restored.path(), &again)));
    assert_eq!(entries(&again)[&lost], b"lost");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn an_attachments_folder_without_any_listed_file_fails_the_run() {
    let site = Site::open().await;
    let stored = [
        site.upload("private-name.txt", b"first").await,
        site.upload("second.txt", b"second").await,
    ];
    let folder = site.blob("attachments");
    let month = site.blob(&stored[0]).parent().unwrap().to_path_buf();
    std::fs::write(site.target(), PREVIOUS).unwrap();

    // An unmounted disk leaves no folder, an empty one, or one with what an
    // interrupted upload or an earlier month left under the mount point.
    for left in ["nothing", "an empty folder", "other files"] {
        let _ = std::fs::remove_dir_all(&folder);
        match left {
            "nothing" => {}
            "an empty folder" => std::fs::create_dir(&folder).unwrap(),
            _ => {
                std::fs::create_dir_all(&month).unwrap();
                std::fs::create_dir(folder.join(".incoming")).unwrap();
                std::fs::write(folder.join(".incoming").join("upload"), b"part").unwrap();
            }
        }
        let output = site.backup(&site.target());
        let error = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{left}: {error}");
        assert_eq!(std::fs::read(site.target()).unwrap(), PREVIOUS, "{left}");
        assert_eq!(site.files(), ["socialspeak.tar"], "{left}");
        assert!(error.contains(folder.to_str().unwrap()), "{error}");
        assert!(error.contains("mounted"), "{error}");
        for private in ["private-name", "second.txt", "lea", "Lea"] {
            assert!(!error.contains(private), "{error}");
        }
    }

    // Once any file is there, the others count as lost one by one.
    let later = site.upload("later.txt", b"later").await;
    let output = site.backup(&site.target());
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert_eq!(entries(&site.target())[&later], b"later");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_server_without_attachments_backs_up_with_or_without_the_folder() {
    let site = Site::open().await;
    let folder = site.blob("attachments");
    assert!(!folder.exists());
    for _ in 0..2 {
        let output = site.backup(&site.target());
        succeeded(&output);
        assert_eq!(stderr(&output), "");
        let saved = entries(&site.target());
        assert_eq!(saved.keys().collect::<Vec<_>>(), ["socialspeak.db"]);
        std::fs::create_dir_all(&folder).unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn runs_at_the_same_time_do_not_share_a_temporary_file() {
    let (one, two) = (Site::open().await, Site::open().await);
    let first = one.upload("one.bin", &vec![1; 2 << 20]).await;
    let second = two.upload("two.bin", &vec![2; 2 << 20]).await;
    for _ in 0..5 {
        // Separate data directories, so `backup.lock` does not take turns.
        let runs: Vec<_> = [&one, &one, &two, &two]
            .map(|site| {
                backup(site.data.path(), &one.target())
                    .stderr(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .into_iter()
            .map(|child| child.wait_with_output().unwrap())
            .collect();
        runs.iter().for_each(succeeded);
        let saved = entries(&one.target());
        assert_eq!(saved.len(), 2);
        let (name, byte) = if saved.contains_key(&first) {
            (&first, 1)
        } else {
            (&second, 2)
        };
        assert_eq!(saved[name].len(), 2 << 20);
        assert!(saved[name].iter().all(|found| *found == byte));
        assert_eq!(one.files(), ["socialspeak.tar"]);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_folder_is_refused_as_the_target() {
    let site = Site::open().await;
    std::fs::create_dir(site.target()).unwrap();
    let output = site.backup(&site.target());
    assert_eq!(output.status.code(), Some(1));
    assert!(site.target().is_dir());
    assert_eq!(site.files(), ["socialspeak.tar"]);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::{
        fs::{FileTypeExt, PermissionsExt, symlink},
        process::ExitStatusExt,
    };

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    /// Runs the backup after `setup` in a shell, for limits and the umask.
    fn backup_after(site: &Site, setup: &str) -> Output {
        Command::new("sh")
            .arg("-c")
            .arg(format!(r#"{setup}; exec "$0" "$@""#))
            .arg(env!("CARGO_BIN_EXE_ss-server"))
            .arg("backup")
            .arg(site.target())
            .arg("--data-dir")
            .arg(site.data.path())
            .output()
            .unwrap()
    }

    // The limit is 1 or 2 MiB, depending on the shell's block size. SQLite's
    // own files stay far below it and the attachment is above it.
    const SMALL_FILES: &str = "ulimit -f 2048";

    // Copying this many bytes keeps a run busy long enough to be killed. They
    // are written out: on Linux the archive takes no time or space for holes.
    const LARGE: usize = 256 << 20;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn only_the_owner_can_read_the_backup_whatever_the_umask() {
        let site = Site::open().await;
        succeeded(&backup_after(&site, "umask 000"));
        assert_eq!(mode(&site.target()), 0o600);

        std::fs::set_permissions(site.target(), std::fs::Permissions::from_mode(0o644)).unwrap();
        succeeded(&backup_after(&site, "umask 000"));
        assert_eq!(mode(&site.target()), 0o600);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_write_error_halfway_keeps_the_previous_backup() {
        let site = Site::open().await;
        site.upload("large.bin", &vec![1; 4 << 20]).await;
        std::fs::write(site.target(), PREVIOUS).unwrap();
        // With the signal ignored, the write fails the way a full disk does.
        let output = backup_after(&site, &format!("trap '' XFSZ; {SMALL_FILES}"));
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(std::fs::read(site.target()).unwrap(), PREVIOUS);
        assert_eq!(site.files(), ["socialspeak.tar"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_killed_run_keeps_the_previous_backup_and_the_next_one_cleans_up() {
        let site = Site::open().await;
        let stored = site.upload("large.bin", b"large").await;
        std::fs::write(site.blob(&stored), vec![1; LARGE]).unwrap();
        let mut attempts = 0..10;
        loop {
            assert!(attempts.next().is_some(), "every run ended before the kill");
            std::fs::write(site.target(), PREVIOUS).unwrap();
            let mut run = backup(site.data.path(), &site.target()).spawn().unwrap();
            while site.files().len() == 1 && run.try_wait().unwrap().is_none() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            run.kill().unwrap();
            let ended = run.wait().unwrap();
            let length = std::fs::metadata(site.target()).unwrap().len();
            if length == PREVIOUS.len() as u64 {
                assert_eq!(ended.signal(), Some(9), "{ended}");
                break;
            }
            // On a busy computer the run can finish first. Then the new
            // backup is in place, and it has to be the whole one.
            assert!(length > LARGE as u64, "{length}");
        }
        assert_eq!(std::fs::read(site.target()).unwrap(), PREVIOUS);
        std::fs::write(site.blob(&stored), b"large").unwrap();
        let files = site.files();
        assert_eq!(files.len(), 2, "{files:?}");
        let partial = files.iter().find(|name| *name != "socialspeak.tar");
        // The partial file was already private while it was being written.
        assert_eq!(mode(&site.out.path().join(partial.unwrap())), 0o600);

        // Files that only look similar belong to someone else.
        let others = [".ss-backup-notes", "abc123.partial"];
        for name in others {
            std::fs::write(site.out.path().join(name), b"keep").unwrap();
        }
        succeeded(&site.backup(&site.target()));
        assert_eq!(site.files(), [others[0], others[1], "socialspeak.tar"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn an_unreadable_attachment_fails_the_run() {
        let site = Site::open().await;
        let stored = site.upload("first.txt", b"first").await;
        let blob = site.blob(&stored);
        std::fs::set_permissions(&blob, std::fs::Permissions::from_mode(0o0)).unwrap();
        if std::fs::File::open(&blob).is_ok() {
            return; // Root reads it anyway.
        }
        std::fs::write(site.target(), PREVIOUS).unwrap();
        let output = site.backup(&site.target());
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(std::fs::read(site.target()).unwrap(), PREVIOUS);
        assert_eq!(site.files(), ["socialspeak.tar"]);
        assert!(stderr(&output).contains(&stored), "{}", stderr(&output));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_link_stays_and_the_file_it_points_at_is_replaced() {
        let site = Site::open().await;
        let real = tempfile::tempdir().unwrap();
        let file = real.path().join("real.tar");
        symlink(&file, site.out.path().join("hop")).unwrap();
        symlink("hop", site.target()).unwrap();
        // First while the file does not exist yet, then over it.
        for _ in 0..2 {
            succeeded(&site.backup(&site.target()));
            assert_eq!(
                std::fs::read_link(site.target()).unwrap(),
                Path::new("hop"),
                "the link itself was replaced"
            );
            assert!(entries(&file).contains_key("socialspeak.db"));
            assert_eq!(mode(&file), 0o600);
            assert_eq!(names(real.path()), ["real.tar"]);
            std::fs::write(&file, PREVIOUS).unwrap();
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_link_that_leads_back_to_itself_is_refused() {
        let site = Site::open().await;
        symlink("socialspeak.tar", site.target()).unwrap();
        assert_eq!(site.backup(&site.target()).status.code(), Some(1));
        assert_eq!(site.files(), ["socialspeak.tar"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn standard_output_and_special_files_are_refused_and_untouched() {
        let site = Site::open().await;
        let log = site.out.path().join("job.log");
        let link = site.out.path().join("link");
        symlink("/dev/stdout", &link).unwrap();
        for target in [Path::new("/dev/stdout"), &link] {
            std::fs::write(&log, PREVIOUS).unwrap();
            let output = backup(site.data.path(), target)
                .stdout(std::fs::File::options().append(true).open(&log).unwrap())
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
            assert!(stderr(&output).contains("regular file"));
            assert_eq!(std::fs::read(&log).unwrap(), PREVIOUS);
        }

        let _socket = std::os::unix::net::UnixListener::bind(site.target()).unwrap();
        let output = site.backup(&site.target());
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).contains("regular file"));
        let kind = std::fs::symlink_metadata(site.target()).unwrap();
        assert!(kind.file_type().is_socket());
        assert_eq!(site.files(), ["job.log", "link", "socialspeak.tar"]);
    }
}
