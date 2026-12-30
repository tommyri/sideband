//! Commands about apps: what they keep, and who installs, changes and removes
//! them.
//!
//! The rules are in [`crate::apps`]. An app somebody can't use answers like
//! one that doesn't exist. Bots can't use apps. The routes that take a file
//! are in [`crate::http::apps`], and call [`Apps`] too.

use std::{collections::HashSet, sync::Arc, time::Duration};

use bytes::Bytes;
use serde_json::{Map, Value, json};
use sqlx::{Connection, SqliteConnection};
use ss_core::{ChannelKind, Id, Permissions};
use ss_proto::{
    v1::{self, ack, app_change},
    validate::id_from_bytes,
};
use tokio::sync::watch;

use super::{CommandReply, Error, moderation::require_no_timeout};
use crate::{
    apps::{
        App, KEPT_MS,
        change::{Change, Changing, Joined, MAX_APP, MAX_CHANGES, join_chat},
        file::{self, AppFile, Problem},
        may_use,
        post::Posts,
        rounds,
        update::{self, Added},
        watch::Watches,
    },
    db::{
        self, NewAuditEntry,
        apps::{self, AppInfo},
        audit_log, channels, roles,
    },
    events::EventBus,
    perms::{AppRoom, PermissionService},
    registry::ConnectionRegistry,
};

/// Lets members read a chat, once it is saved and with the writer still held.
fn let_in(perms: &PermissionService, app: App, chat: &Joined) {
    let room = AppRoom {
        only_for: app.only_for,
        opens: chat.opens,
    };
    perms.set_app_chat(chat.channel, &chat.members, room);
}

const UNKNOWN: Error = Error::NotFound("unknown app");
const CHANGED: Error = Error::Conflict("someone changed this app first");
/// Apps on one server, with those that can still be brought back.
const MAX_APPS: usize = 50;
const DELETE_EVERY: Duration = Duration::from_hours(1);

/// Commands about what apps keep.
pub(crate) struct Apps {
    perms: Arc<PermissionService>,
    watches: Arc<Watches>,
}

impl Apps {
    /// Sends updates until `stop`.
    pub(crate) fn start(
        perms: Arc<PermissionService>,
        registry: Arc<ConnectionRegistry>,
        bus: EventBus,
        mut stop: watch::Receiver<bool>,
    ) -> Self {
        let watches = Arc::new(Watches::new(Arc::clone(&perms), registry));
        watches.start(stop.clone());
        let posts = Posts {
            perms: Arc::clone(&perms),
            watches: Arc::clone(&watches),
            bus,
        };
        let mut stopped = stop.clone();
        tokio::spawn(async move {
            tokio::select! {
                biased;
                _ = stopped.changed() => {}
                () = posts.run() => {}
            }
        });
        let old = (Arc::clone(&perms), Arc::clone(&watches));
        tokio::spawn(async move {
            tokio::select! {
                biased;
                _ = stop.changed() => {}
                () = delete_old(&old.0, &old.1) => {}
            }
        });
        Self { perms, watches }
    }

    /// Dispatches the app commands. Other messages return `None`.
    pub(crate) async fn dispatch(
        &self,
        actor: Id,
        conn: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        let done = match msg {
            v1::client_envelope::Msg::WatchApp(command) => self.watch(actor, conn, command).await,
            v1::client_envelope::Msg::UnwatchApp(command) => self.unwatch(conn, command).await,
            v1::client_envelope::Msg::ChangeApp(command) => self.change(actor, command).await,
            v1::client_envelope::Msg::WatchApps(_) => self.watch_list(actor, conn).await,
            v1::client_envelope::Msg::SetAppAccess(command) => {
                self.set_access(actor, command).await
            }
            v1::client_envelope::Msg::RemoveApp(command) => self.remove_app(actor, command).await,
            v1::client_envelope::Msg::RestoreApp(command) => self.restore(actor, command).await,
            v1::client_envelope::Msg::DeleteApp(command) => self.delete(actor, command).await,
            _ => return None,
        };
        Some(done.map(|()| CommandReply {
            ack: ack::Result::Empty(v1::Empty {}),
            events: Vec::new(),
        }))
    }

    /// Someone was banned or let in again, so apps don't wait for the wrong
    /// people.
    pub(crate) async fn members_changed(&self) {
        self.watches.touch_all().await;
    }

    async fn watch(&self, actor: Id, conn: Id, command: &v1::WatchApp) -> Result<(), Error> {
        let id = app_id(&command.app_id)?;
        let app = {
            let mut reader = self.perms.pool().read().await?;
            App::load(&mut reader, id).await?
        };
        let app = app
            .filter(|app| app.may_use(&self.perms, actor))
            .ok_or(UNKNOWN)?;
        let day = command
            .round
            .as_deref()
            .map(|day| {
                let rounds = app.rules.round.as_ref()?;
                let day = rounds::date(day)?;
                (rounds.starts_on(day) && day <= rounds.open_at(self.watches.now()).day)
                    .then_some(day)
            })
            .map(|day| day.ok_or(Error::NotFound("there is no such round")))
            .transpose()?;
        self.watches
            .watch((conn, command.watch_id), actor, id, day)
            .await
    }

    async fn watch_list(&self, actor: Id, conn: Id) -> Result<(), Error> {
        if self.perms.is_bot(actor) {
            return Err(Error::Forbidden("bots can't use apps"));
        }
        self.watches.watch_list(conn, actor).await
    }

    async fn remove_app(&self, actor: Id, command: &v1::RemoveApp) -> Result<(), Error> {
        self.remove(actor, app_id(&command.app_id)?).await
    }

    async fn unwatch(&self, conn: Id, command: &v1::UnwatchApp) -> Result<(), Error> {
        self.watches.unwatch((conn, command.watch_id)).await;
        Ok(())
    }

    async fn change(&self, actor: Id, command: &v1::ChangeApp) -> Result<(), Error> {
        let id = app_id(&command.app_id)?;
        if command.changes.is_empty() || command.changes.len() > MAX_CHANGES {
            return Err(Error::Invalid("send 1 to 50 changes"));
        }
        let changes = command
            .changes
            .iter()
            .map(read)
            .collect::<Result<Vec<_>, _>>()?;
        let (perms, watches) = (Arc::clone(&self.perms), Arc::clone(&self.watches));
        let round = command.round.clone();
        // On its own, so a connection that drops can't stop it between
        // saving and telling the others.
        tokio::spawn(async move {
            let mut writer = perms.pool().write().await;
            let mut tx = writer.begin().await.map_err(db::Error::from)?;
            let app = App::load(&mut tx, id)
                .await?
                .filter(|app| app.may_use(&perms, actor))
                .ok_or(UNKNOWN)?;
            // Someone in a timeout can look, not take part.
            require_no_timeout(&mut tx, actor).await?;
            let changing = Changing {
                conn: &mut tx,
                app: &app,
                user: actor,
                manager: perms.holds(actor, None, Permissions::MANAGE_APPS),
                now: watches.now(),
                round: round.as_deref(),
            };
            let joined = changing.apply(changes).await?;
            tx.commit().await.map_err(db::Error::from)?;
            // With the writer held, so what is patched is never older than
            // what is there.
            if let Some(chat) = joined {
                let_in(&perms, app, &chat);
            }
            watches.touch(id);
            Ok(())
        })
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "a change to an app stopped");
            Err(Error::Conflict("that wasn't saved"))
        })
    }

    /// Reads a file that someone may install, or use to update `app`. Nothing
    /// is saved.
    pub(crate) async fn check(
        &self,
        actor: Id,
        app: Option<Id>,
        bytes: Bytes,
    ) -> Result<AppFile, Refusal> {
        self.require_manager(actor)?;
        let file = read_file(bytes).await?;
        let mut reader = self.perms.pool().read().await?;
        match app {
            None => self.fits_new(&mut reader, &file).await?,
            Some(app) => {
                self.fits_update(&mut reader, app, &file).await?;
            }
        }
        Ok(file)
    }

    /// Installs an app that only these roles may use, or everyone.
    pub(crate) async fn install(
        &self,
        actor: Id,
        bytes: Bytes,
        only_for: Option<Vec<Id>>,
        posts_in: Option<Id>,
    ) -> Result<Id, Refusal> {
        self.require_manager(actor)?;
        let file = read_file(bytes.clone()).await?;
        let id = Id::generate();
        let mut writer = self.perms.pool().write().await;
        self.require_manager(actor)?;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        self.fits_new(&mut tx, &file).await?;
        roles_exist(&mut tx, only_for.as_deref()).await?;
        apps::insert(&mut tx, id, &file, &bytes, actor, self.watches.now()).await?;
        apps::set_access(&mut tx, id, only_for.as_deref()).await?;
        if let Some(channel) = posts_in {
            self.may_post(&mut tx, actor, file.rules.post.is_some(), channel)
                .await?;
            apps::set_post_channel(&mut tx, id, posts_in, self.watches.now()).await?;
        }
        let details = json!({
            "name": file.rules.name, "version": file.version, "author": file.author,
            "roleIds": role_names(only_for.as_deref()), "postsIn": posts_in.map(|id| id.to_string()),
        });
        audit(&mut tx, Some(actor), "app.install", id, &details).await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.watches.touch_list();
        Ok(id)
    }

    /// Puts a new version of an app in place of the one at `revision`. What it
    /// keeps stays.
    pub(crate) async fn update(
        &self,
        actor: Id,
        id: Id,
        revision: u32,
        bytes: Bytes,
    ) -> Result<(), Refusal> {
        self.require_manager(actor)?;
        let file = read_file(bytes.clone()).await?;
        let mut writer = self.perms.pool().write().await;
        self.require_manager(actor)?;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let (before, added) = self.fits_update(&mut tx, id, &file).await?;
        if before.revision != revision {
            return Err(CHANGED.into());
        }
        apps::replace_file(&mut tx, id, &file, &bytes, &added).await?;
        let details = json!({
            "name": file.rules.name, "from": before.version, "version": file.version,
        });
        audit(&mut tx, Some(actor), "app.update", id, &details).await?;
        let app = App::load(&mut tx, id).await?.ok_or(UNKNOWN)?;
        let joined = Box::pin(join_chat(&mut tx, &app, self.watches.now())).await?;
        tx.commit().await.map_err(db::Error::from)?;
        if let Some(chat) = joined {
            let_in(&self.perms, app, &chat);
        }
        self.changed(id);
        Ok(())
    }

    /// The hash and the file of an app that `actor` can use or manages.
    pub(crate) async fn file(&self, actor: Id, id: Id) -> Result<(Vec<u8>, Vec<u8>), Error> {
        let mut reader = self.perms.pool().read().await?;
        let app = self.kept(&mut reader, id).await?;
        let can_use =
            app.removed_at.is_none() && may_use(&self.perms, app.only_for.as_deref(), actor);
        if !can_use && self.require_manager(actor).is_err() {
            return Err(UNKNOWN);
        }
        apps::file(&mut reader, id).await?.ok_or(UNKNOWN)
    }

    async fn set_access(&self, actor: Id, command: &v1::SetAppAccess) -> Result<(), Error> {
        self.require_manager(actor)?;
        let id = app_id(&command.app_id)?;
        let roles = command
            .role_ids
            .iter()
            .map(|role| id_from_bytes(role).map_err(|_| Error::Invalid("role id must be 16 bytes")))
            .collect::<Result<Vec<_>, _>>()?;
        if command.everyone && !roles.is_empty() {
            return Err(Error::Invalid("choose everyone or some roles, not both"));
        }
        let only_for = (!command.everyone).then_some(roles);
        let posts_in = command
            .post_channel_id
            .as_deref()
            .map(|id| id_from_bytes(id).map_err(|_| Error::Invalid("channel id must be 16 bytes")))
            .transpose()?;
        let mut writer = self.perms.pool().write().await;
        self.require_manager(actor)?;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let app = self.installed(&mut tx, id).await?;
        if app.revision != command.revision {
            return Err(CHANGED);
        }
        roles_exist(&mut tx, only_for.as_deref()).await?;
        apps::set_access(&mut tx, id, only_for.as_deref()).await?;
        if posts_in != app.post_channel {
            if let Some(channel) = posts_in {
                let installed = App::load(&mut tx, id).await?.ok_or(UNKNOWN)?;
                self.may_post(&mut tx, actor, installed.rules.post.is_some(), channel)
                    .await?;
            }
            apps::set_post_channel(&mut tx, id, posts_in, self.watches.now()).await?;
        }
        let details = json!({
            "name": app.name, "roleIds": role_names(only_for.as_deref()),
            "postsIn": posts_in.map(|id| id.to_string()),
        });
        audit(&mut tx, Some(actor), "app.access", id, &details).await?;
        tx.commit().await.map_err(db::Error::from)?;
        // Who may read its chats follows from this.
        self.perms.reload().await?;
        self.changed(id);
        Ok(())
    }

    /// Takes an app away from everyone. It can be brought back for a while.
    pub(crate) async fn remove(&self, actor: Id, id: Id) -> Result<(), Error> {
        self.require_manager(actor)?;
        let mut writer = self.perms.pool().write().await;
        self.require_manager(actor)?;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let app = self.installed(&mut tx, id).await?;
        apps::set_removed(&mut tx, id, Some(self.watches.now())).await?;
        let details = json!({ "name": app.name });
        audit(&mut tx, Some(actor), "app.remove", id, &details).await?;
        tx.commit().await.map_err(db::Error::from)?;
        // Who may read its chats follows from this.
        self.perms.reload().await?;
        self.changed(id);
        Ok(())
    }

    async fn restore(&self, actor: Id, command: &v1::RestoreApp) -> Result<(), Error> {
        self.require_manager(actor)?;
        let id = app_id(&command.app_id)?;
        let mut writer = self.perms.pool().write().await;
        self.require_manager(actor)?;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let app = self.removed(&mut tx, id).await?;
        apps::set_removed(&mut tx, id, None).await?;
        // What closed while it was away gets no post.
        apps::set_post_channel(&mut tx, id, app.post_channel, self.watches.now()).await?;
        let details = json!({ "name": app.name });
        audit(&mut tx, Some(actor), "app.restore", id, &details).await?;
        tx.commit().await.map_err(db::Error::from)?;
        // Who may read its chats follows from this.
        self.perms.reload().await?;
        self.changed(id);
        Ok(())
    }

    async fn delete(&self, actor: Id, command: &v1::DeleteApp) -> Result<(), Error> {
        self.require_manager(actor)?;
        let id = app_id(&command.app_id)?;
        let mut writer = self.perms.pool().write().await;
        self.require_manager(actor)?;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let app = self.removed(&mut tx, id).await?;
        apps::delete(&mut tx, id).await?;
        let details = json!({ "name": app.name });
        audit(&mut tx, Some(actor), "app.delete", id, &details).await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.watches.touch_list();
        Ok(())
    }

    /// Something about one app changed: who can use it, or what it is.
    fn changed(&self, id: Id) {
        self.watches.touch(id);
        self.watches.touch_list();
    }

    /// An app that is installed, or removed less than a week ago.
    async fn kept(&self, conn: &mut SqliteConnection, id: Id) -> Result<AppInfo, Error> {
        let now = self.watches.now();
        apps::all(conn)
            .await?
            .into_iter()
            .find(|app| app.id == id)
            .filter(|app| app.removed_at.is_none_or(|at| at + KEPT_MS > now))
            .ok_or(UNKNOWN)
    }

    async fn installed(&self, conn: &mut SqliteConnection, id: Id) -> Result<AppInfo, Error> {
        let app = self.kept(conn, id).await?;
        if app.removed_at.is_some() {
            return Err(Error::Conflict("this app was removed"));
        }
        Ok(app)
    }

    async fn removed(&self, conn: &mut SqliteConnection, id: Id) -> Result<AppInfo, Error> {
        let app = self.kept(conn, id).await?;
        if app.removed_at.is_none() {
            return Err(Error::Conflict("this app isn't removed"));
        }
        Ok(app)
    }

    /// Whether this file is an app that isn't here yet.
    async fn fits_new(&self, conn: &mut SqliteConnection, file: &AppFile) -> Result<(), Refusal> {
        // Also those that wait to be deleted, so nothing is in the way later.
        let all = apps::all(conn).await?;
        let same = all
            .iter()
            .find(|app| app.author_key == file.key && app.name_id == file.name_id);
        if let Some(app) = same {
            let problem = if app.removed_at.is_some() {
                Problem::new(
                    "removed",
                    "this app was removed. Bring it back or delete it first",
                )
            } else {
                Problem::new("installed", "this app is here already. Update it instead")
            };
            return Err(problem.about(app.id).into());
        }
        if all.len() >= MAX_APPS {
            return Err(Problem::new("full", "a server can have 50 apps").into());
        }
        Ok(())
    }

    /// Whether this file is a new version of an app, and what its entries
    /// need.
    async fn fits_update(
        &self,
        conn: &mut SqliteConnection,
        id: Id,
        file: &AppFile,
    ) -> Result<(AppInfo, Added), Refusal> {
        let before = self.installed(conn, id).await?;
        if before.name_id != file.name_id {
            return Err(Problem::new("other_app", "this is another app").into());
        }
        if before.author_key != file.key {
            return Err(Problem::new("other_author", "someone else signed this").into());
        }
        let app = App::load(conn, id).await?.ok_or(UNKNOWN)?;
        let added = update::compare(&app.rules, &file.rules)
            .map_err(|error| Problem::new("cant_update", error))?;
        if !added.is_empty() && apps::size_with(conn, id, &added).await? > MAX_APP {
            let text = "the new fields don't fit: an app can keep 50 MB";
            return Err(Problem::new("cant_update", text).into());
        }
        Ok((before, added))
    }

    /// Whether `actor` may let an app post in `channel`. It has to be one they
    /// could write in themselves.
    async fn may_post(
        &self,
        conn: &mut SqliteConnection,
        actor: Id,
        posts: bool,
        channel: Id,
    ) -> Result<(), Error> {
        if !posts {
            return Err(Error::Invalid("this app doesn't post"));
        }
        self.perms
            .check(actor, Some(channel), Permissions::VIEW_CHANNEL)
            .map_err(|_| Error::NotFound("unknown channel"))?;
        self.perms
            .check(actor, Some(channel), Permissions::SEND_MESSAGES)
            .map_err(|_| Error::Forbidden("you can't write in that channel"))?;
        let there = channels::get(conn, channel)
            .await?
            .filter(|channel| channel.deleted_at.is_none())
            .ok_or(Error::NotFound("unknown channel"))?;
        if there.kind == ChannelKind::Text {
            Ok(())
        } else {
            Err(Error::Invalid("not a text channel"))
        }
    }

    /// For the routes, before they read a file.
    pub(crate) fn may_manage(&self, actor: Id) -> Result<(), Error> {
        self.require_manager(actor)
    }

    fn require_manager(&self, actor: Id) -> Result<(), Error> {
        if self.perms.is_bot(actor) {
            return Err(Error::Forbidden("bots can't manage apps"));
        }
        self.perms
            .check(actor, None, Permissions::MANAGE_APPS)
            .map_err(|_| Error::Forbidden("you can't manage apps"))
    }
}

/// Why an app wasn't installed or updated.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// The file can't be used here.
    Problem(Problem),
    Other(Error),
}

impl From<Problem> for Refusal {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

impl From<db::Error> for Refusal {
    fn from(error: db::Error) -> Self {
        Self::Other(error.into())
    }
}

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Problem(problem) => Self::Refused(problem.text),
            Refusal::Other(error) => error,
        }
    }
}

/// Away from the other work: a large file takes a moment.
async fn read_file(bytes: Bytes) -> Result<AppFile, Refusal> {
    match tokio::task::spawn_blocking(move || file::read(&bytes)).await {
        Ok(read) => Ok(read?),
        Err(error) => {
            tracing::error!(%error, "reading an app's file stopped");
            Err(Problem::new("not_an_app", "the file can't be read").into())
        }
    }
}

async fn roles_exist(conn: &mut SqliteConnection, roles: Option<&[Id]>) -> Result<(), Error> {
    let Some(roles) = roles else {
        return Ok(());
    };
    if roles.is_empty() {
        return Err(Error::Invalid("choose at least one role"));
    }
    let known: HashSet<Id> = roles::list(conn)
        .await?
        .into_iter()
        .map(|role| role.id)
        .collect();
    if roles.iter().all(|role| known.contains(role)) {
        Ok(())
    } else {
        Err(Error::NotFound("unknown role"))
    }
}

/// `null` is everyone.
fn role_names(roles: Option<&[Id]>) -> Option<Vec<String>> {
    roles.map(|roles| roles.iter().map(Id::to_string).collect())
}

/// Deletes apps that were removed a week ago, now and every hour.
async fn delete_old(perms: &PermissionService, watches: &Watches) {
    loop {
        match delete_removed_before(perms, watches.now() - KEPT_MS).await {
            Ok(0) => {}
            Ok(_) => watches.touch_list(),
            Err(error) => tracing::warn!(%error, "removed apps were not deleted"),
        }
        tokio::time::sleep(DELETE_EVERY).await;
    }
}

async fn delete_removed_before(perms: &PermissionService, before: i64) -> Result<usize, db::Error> {
    let old = |app: &AppInfo| app.removed_at.is_some_and(|at| at <= before);
    if !apps::all(&mut *perms.pool().read().await?)
        .await?
        .iter()
        .any(old)
    {
        return Ok(0);
    }
    let mut writer = perms.pool().write().await;
    let mut tx = writer.begin().await?;
    // Read again: someone may have brought one back.
    let mut apps = apps::all(&mut tx).await?;
    apps.retain(old);
    for app in &apps {
        apps::delete(&mut tx, app.id).await?;
        audit(
            &mut tx,
            None,
            "app.delete",
            app.id,
            &json!({ "name": app.name }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(apps.len())
}

async fn audit(
    conn: &mut SqliteConnection,
    actor: Option<Id>,
    action: &str,
    app: Id,
    details: &Value,
) -> Result<(), db::Error> {
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: actor,
            action: action.to_owned(),
            target_kind: "app".to_owned(),
            target_id: Some(app),
            details: details.to_string(),
        },
    )
    .await?;
    Ok(())
}

fn app_id(bytes: &[u8]) -> Result<Id, Error> {
    id_from_bytes(bytes).map_err(|_| Error::Invalid("app id must be 16 bytes"))
}

fn read(change: &v1::AppChange) -> Result<Change, Error> {
    let entry = |bytes: &[u8]| {
        id_from_bytes(bytes).map_err(|_| Error::Invalid("entry id must be 16 bytes"))
    };
    Ok(match &change.change {
        Some(app_change::Change::Add(add)) => Change::Add {
            list: add.list.clone(),
            id: entry(&add.id)?,
            item: object(&add.item)?,
        },
        Some(app_change::Change::Edit(edit)) => Change::Edit {
            list: edit.list.clone(),
            id: entry(&edit.id)?,
            to: object(&edit.to)?,
        },
        Some(app_change::Change::Remove(remove)) => Change::Remove {
            list: remove.list.clone(),
            id: entry(&remove.id)?,
        },
        None => return Err(Error::Invalid("a change must add, edit or remove")),
    })
}

fn object(text: &str) -> Result<Map<String, Value>, Error> {
    serde_json::from_str(text).map_err(|_| Error::Invalid("the fields must be a JSON object"))
}
