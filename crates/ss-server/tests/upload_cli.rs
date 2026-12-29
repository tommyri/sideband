//! Operator cleanup through the real binary on a disposable server.

mod cli;

use serde_json::Value;
use ss_core::{ChannelKind, Id, UserKind};
use ss_server::{db, storage::Store};
use std::{fs::File, process::Command, sync::Arc};

struct Site {
    pool: Arc<db::Pool>,
    store: Store,
    member: Id,
    dir: tempfile::TempDir,
}

impl Site {
    async fn open() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            db::Pool::open(dir.path().join("socialspeak.db"))
                .await
                .unwrap(),
        );
        let store = Store::open(pool.clone()).await.unwrap();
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
            pool,
            store,
            member,
            dir,
        }
    }

    async fn upload(&self, name: &str, kind: ChannelKind, contents: &[u8]) -> (Id, Id, Id) {
        let saved = self.store.save(self.member, name, contents).await.unwrap();
        let channel = Id::generate();
        let message = Id::generate();
        let mut writer = self.pool.write().await;
        db::channels::insert(
            &mut writer,
            db::NewChannel {
                id: channel,
                kind,
                name: "chat".into(),
                topic: None,
                parent_id: None,
                position: 0,
                voice_profile: None,
                voice_bitrate: None,
                user_limit: None,
                created_by: self.member,
            },
        )
        .await
        .unwrap();
        db::messages::insert_with_id(
            &mut writer,
            message,
            db::NewMessage {
                channel_id: channel,
                author_id: Some(self.member),
                webhook_id: None,
                webhook_name: None,
                content: "Keep this message".into(),
                reply_to: None,
                mentions: vec![],
                mentions_everyone: false,
            },
        )
        .await
        .unwrap();
        db::attachments::set_message(&mut writer, saved.id, Some(message))
            .await
            .unwrap();
        (saved.id, channel, message)
    }

    fn cli(&self, args: &[&str]) -> Result<Value, String> {
        let output = cli::output(
            Command::new(env!("CARGO_BIN_EXE_ss-server"))
                .arg("uploads")
                .args(args)
                .arg("--data-dir")
                .arg(self.dir.path()),
        );
        if !output.status.success() {
            return Err(String::from_utf8(output.stderr).unwrap());
        }
        Ok(serde_json::from_slice(&output.stdout).unwrap())
    }
}

#[tokio::test]
async fn cleanup_requires_an_offline_confirmation_of_the_exact_preview() {
    let site = Site::open().await;
    let (file, channel, message) = site.upload("take.txt", ChannelKind::Text, b"take").await;
    let row = db::attachments::get(&mut site.pool.read().await.unwrap(), file)
        .await
        .unwrap()
        .unwrap();
    let path = site.dir.path().join(row.storage_path);
    let args = ["cleanup", "--larger-than", "2"];
    let preview = site.cli(&args).unwrap();
    assert_eq!(preview["usage"]["files"], 1);
    let confirm = [
        "cleanup",
        "--larger-than",
        "2",
        "--confirm",
        preview["token"].as_str().unwrap(),
    ];
    let lock = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(site.dir.path().join("uploads.lock"))
        .unwrap();
    lock.try_lock_shared().unwrap();
    assert!(site.cli(&confirm).unwrap_err().contains("Stop the server"));
    drop(lock);
    let _ = site.upload("leave.txt", ChannelKind::Text, b"leave").await;
    assert!(site.cli(&confirm).unwrap_err().contains("preview again"));
    assert!(path.is_file());
    let review = site
        .cli(&["cleanup", "--channel", &channel.to_string()])
        .unwrap();
    let result = site
        .cli(&[
            "cleanup",
            "--channel",
            &channel.to_string(),
            "--confirm",
            review["token"].as_str().unwrap(),
        ])
        .unwrap();
    assert_eq!(result["removed"]["files"], 1);
    assert_eq!(result["pendingUnlinks"], 0);
    assert!(!path.exists());
    let mut reader = site.pool.read().await.unwrap();
    assert_eq!(
        db::messages::get(&mut reader, message)
            .await
            .unwrap()
            .unwrap()
            .content,
        "Keep this message"
    );
    let retired = db::retention::for_message(&mut reader, message)
        .await
        .unwrap();
    assert_eq!(retired[0].reason, Some(db::retention::Reason::Removed));
    let audit = db::audit_log::recent(&mut reader, 10).await.unwrap();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].action, "storage.cleanup");
    assert!(audit[0].actor_id.is_none());
    let details: Value = serde_json::from_str(&audit[0].details).unwrap();
    assert_eq!(details["operator"], true);
    assert_eq!(details["rule"]["kind"], "channel");
    assert_eq!(details["files"], 1);
}

#[tokio::test]
async fn only_explicit_server_wide_size_or_date_rules_cover_private_uploads() {
    let site = Site::open().await;
    let (file, _, _) = site
        .upload("readme.txt", ChannelKind::Text, b"readme")
        .await;
    let (second, _, _) = site
        .upload("in-room.txt", ChannelKind::Voice, b"readme")
        .await;
    let (private, _, _) = site.upload("secret.txt", ChannelKind::Dm, b"private").await;
    let page = site
        .cli(&["list", "--sort", "oldest", "--limit", "1"])
        .unwrap();
    assert_eq!(page["usage"]["files"], 3);
    assert_eq!(page["files"].as_array().unwrap().len(), 1);
    assert_eq!(page["members"][0]["files"], 2);
    assert_eq!(page["usage"]["privateFiles"], 1);
    assert!(!page.to_string().contains("secret.txt"));
    let picked = site
        .cli(&[
            "cleanup",
            "--id",
            &file.to_string(),
            "--id",
            &second.to_string(),
        ])
        .unwrap();
    assert_eq!(picked["usage"]["bytes"], 12);
    assert_eq!(picked["usage"]["reclaimableBytes"], 6);
    assert!(
        site.cli(&["cleanup", "--id", &private.to_string()])
            .is_err()
    );
    let member = site.member.to_string();
    assert!(
        site.cli(&["cleanup", "--member", &member, "--server-wide"])
            .is_err()
    );
    assert!(
        site.cli(&["cleanup", "--id", &file.to_string(), "--larger-than", "0"])
            .is_err()
    );
    assert!(site.cli(&["cleanup"]).is_err());
    assert_eq!(
        site.cli(&["cleanup", "--member", &member]).unwrap()["usage"]["files"],
        2
    );
    let date = site
        .cli(&["cleanup", "--older-than", "2099-01-01", "--server-wide"])
        .unwrap();
    assert_eq!(date["usage"]["files"], 3);
    let all = site
        .cli(&["cleanup", "--larger-than", "0", "--server-wide"])
        .unwrap();
    assert_eq!(all["usage"]["privateBytes"], 7);
    assert!(!all.to_string().contains(&private.to_string()));
    let removed = site
        .cli(&[
            "cleanup",
            "--larger-than",
            "0",
            "--server-wide",
            "--confirm",
            all["token"].as_str().unwrap(),
        ])
        .unwrap();
    assert_eq!(removed["removed"]["files"], 3);
    assert_eq!(site.cli(&["list"]).unwrap()["usage"]["files"], 0);
}
