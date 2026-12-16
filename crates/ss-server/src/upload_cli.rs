//! Operator access to the same storage inventory, preview and cleanup as the
//! desktop. Only the live server can notify connected clients of removals.

use anyhow::Context;
use chrono::NaiveDate;
use clap::{ArgGroup, Subcommand};
use serde_json::json;
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use ss_core::Id;
use ss_server::{
    db::{
        self,
        attachments::inventory::{self, Group, Rule, Sort},
    },
    uploads::{self, Change},
};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Args {
    /// Directory containing the server's socialspeak.db.
    #[arg(long, global = true, default_value_os_t = super::default_data_dir())]
    data_dir: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Show upload totals, files and channel and member breakdowns.
    List {
        /// List the largest or the oldest files first.
        #[arg(long, default_value = "largest", value_parser = ["largest", "oldest"])]
        sort: String,
        /// Rows to skip in each list.
        #[arg(long, default_value_t = 0)]
        offset: u32,
        /// Rows per list (1–100).
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
    },
    /// Preview one rule. To remove files permanently, stop the server and repeat with --confirm TOKEN.
    Cleanup {
        #[command(flatten)]
        filter: Filter,
        /// Commit the exact preview. This cannot be undone.
        #[arg(long, value_name = "TOKEN", allow_hyphen_values = true)]
        confirm: Option<String>,
    },
}

#[derive(clap::Args)]
#[command(group(ArgGroup::new("rule").required(true).args(["id", "channel", "member", "older_than", "larger_than"])))]
struct Filter {
    /// Attachment ID from the list. Repeat for up to 1,000 distinct files.
    #[arg(long)]
    id: Vec<Id>,
    /// Remove a server channel's uploads.
    #[arg(long)]
    channel: Option<Id>,
    /// Remove a member's uploads in server channels.
    #[arg(long)]
    member: Option<Id>,
    /// Uploaded before midnight UTC at the start of this date.
    #[arg(long, value_name = "YYYY-MM-DD")]
    older_than: Option<NaiveDate>,
    /// Files strictly larger than this many bytes.
    #[arg(long, value_name = "BYTES", value_parser = clap::value_parser!(i64).range(0..))]
    larger_than: Option<i64>,
    /// Also include private uploads in an age or size rule.
    #[arg(long, conflicts_with_all = ["id", "channel", "member"])]
    server_wide: bool,
}

impl Filter {
    fn rule(self) -> Rule {
        if let Some(channel_id) = self.channel {
            Rule::Channel { channel_id }
        } else if let Some(member_id) = self.member {
            Rule::Member { member_id }
        } else if let Some(date) = self.older_than {
            Rule::OlderThan {
                before_ms: date
                    .and_time(chrono::NaiveTime::MIN)
                    .and_utc()
                    .timestamp_millis(),
                server_wide: self.server_wide,
            }
        } else if let Some(bytes) = self.larger_than {
            Rule::LargerThan {
                bytes,
                server_wide: self.server_wide,
            }
        } else {
            Rule::Selection { ids: self.id }
        }
    }
}

// A separate advisory lock lets run and online backup coexist, and excludes
// offline removal. Never unlink this file while another process can hold it.
fn lock_file(data_dir: &Path) -> std::io::Result<File> {
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(data_dir.join("uploads.lock"))
}

pub fn active(data_dir: &Path) -> anyhow::Result<File> {
    std::fs::create_dir_all(data_dir)?;
    let file = lock_file(data_dir)?;
    file.try_lock_shared()
        .context("Upload cleanup in progress. Try again when it finishes.")?;
    Ok(file)
}

async fn channels(conn: &mut SqliteConnection) -> Result<Vec<Id>, db::Error> {
    Ok(db::channels::list_guild(conn)
        .await?
        .into_iter()
        .map(|c| c.id)
        .collect())
}

pub async fn run(args: Args) -> anyhow::Result<()> {
    let path = args.data_dir.join("socialspeak.db");
    db::check(&path).await?;
    let action = match args.action {
        Action::Cleanup {
            filter,
            confirm: Some(token),
        } => {
            let change = Change::Cleanup {
                rule: filter.rule(),
            };
            return commit(&args.data_dir, &change, &token).await;
        }
        action => action,
    };
    let options = SqliteConnectOptions::new().filename(&path).read_only(true);
    let mut conn = SqliteConnection::connect_with(&options).await?;
    let mut tx = conn.begin().await?;
    let visible = channels(&mut tx).await?;
    let output = match action {
        Action::List {
            sort,
            offset,
            limit,
        } => {
            let sort = if sort == "oldest" {
                Sort::Oldest
            } else {
                Sort::Largest
            };
            json!({
                "usage": inventory::usage(&mut tx, &visible, None).await?,
                "files": inventory::files(&mut tx, &visible, sort, offset, limit).await?,
                "channels": inventory::breakdown(&mut tx, &visible, Group::Channel, offset, limit).await?,
                "members": inventory::breakdown(&mut tx, &visible, Group::Member, offset, limit).await?,
            })
        }
        Action::Cleanup { filter, .. } => {
            let change = Change::Cleanup {
                rule: filter.rule(),
            };
            let preview = uploads::review(&mut tx, &visible, None, &change).await?;
            json!({
                "token": preview.token,
                "usage": preview.usage,
                "warning": "Preview only. Confirming permanently removes matching uploads. This cannot be undone."
            })
        }
    };
    tx.commit().await?;
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

async fn commit(data_dir: &Path, change: &Change, token: &str) -> anyhow::Result<()> {
    let lock = lock_file(data_dir)?;
    lock.try_lock().context(
        "Stop the server and wait for backups or other cleanups to finish before confirming.",
    )?;
    let pool = db::Pool::open(data_dir.join("socialspeak.db")).await?;
    let mut writer = pool.write().await;
    let mut tx = writer.begin_with("BEGIN IMMEDIATE").await?;
    let visible = channels(&mut tx).await?;
    let result = uploads::apply(&mut tx, &visible, None, change, token)
        .await
        .context("Cleanup refused. Review the current files and preview again.")?;
    tx.commit().await?;
    drop(writer);
    while db::retention::unlink_pending(&pool, data_dir, 256)
        .await
        .context("Removal committed. Disk cleanup will retry on server startup.")?
        == 256
    {}
    let pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pending_attachment_unlinks")
        .fetch_one(&mut *pool.read().await?)
        .await?;
    let output = json!({"removed": result.usage, "pendingUnlinks": pending});
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
