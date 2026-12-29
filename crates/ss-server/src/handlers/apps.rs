//! `WatchApp`, `UnwatchApp` and `ChangeApp`, and installing an app.
//!
//! The rules are in [`crate::apps`]. An app somebody can't use answers like
//! one that doesn't exist. Bots can't use apps.

use std::sync::Arc;

use serde_json::{Map, Value};
use sqlx::Connection;
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ack, app_change},
    validate::id_from_bytes,
};
use tokio::sync::watch;

use super::{CommandReply, Error, moderation::require_no_timeout};
use crate::{
    apps::{
        App,
        change::{Change, Changing, MAX_CHANGES},
        rounds, rules,
        watch::Watches,
    },
    db::{self, NewAuditEntry, apps, audit_log},
    perms::PermissionService,
    registry::ConnectionRegistry,
};

const UNKNOWN: Error = Error::NotFound("unknown app");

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
        stop: watch::Receiver<bool>,
    ) -> Self {
        let watches = Arc::new(Watches::new(Arc::clone(&perms), registry));
        watches.start(stop);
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
            changing.apply(changes).await?;
            tx.commit().await.map_err(db::Error::from)?;
            watches.touch(id);
            Ok(())
        })
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "a change to an app stopped");
            Err(Error::Conflict("that wasn't saved"))
        })
    }

    /// Installs an app that only these roles may use, or everyone. The command for it
    /// comes with the Apps page (#87).
    pub(crate) async fn install(
        &self,
        actor: Id,
        rules: &str,
        only_for: Option<&[Id]>,
    ) -> Result<Id, Error> {
        self.require_manager(actor)?;
        let name = rules::parse(rules).map_err(Error::Refused)?.name;
        let id = Id::generate();
        let mut writer = self.perms.pool().write().await;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        apps::insert(&mut tx, id, rules, only_for, actor, self.watches.now()).await?;
        audit(&mut tx, actor, "app.install", id, &name).await?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok(id)
    }

    /// Removes an app and everything it keeps.
    pub(crate) async fn remove(&self, actor: Id, id: Id) -> Result<(), Error> {
        self.require_manager(actor)?;
        let mut writer = self.perms.pool().write().await;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let app = App::load(&mut tx, id).await?.ok_or(UNKNOWN)?;
        apps::delete(&mut tx, id).await?;
        audit(&mut tx, actor, "app.remove", id, &app.rules.name).await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.watches.touch(id);
        Ok(())
    }

    fn require_manager(&self, actor: Id) -> Result<(), Error> {
        self.perms
            .check(actor, None, Permissions::MANAGE_APPS)
            .map_err(|_| Error::Forbidden("you can't manage apps"))
    }
}

async fn audit(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    action: &str,
    app: Id,
    name: &str,
) -> Result<(), db::Error> {
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: Some(actor),
            action: action.to_owned(),
            target_kind: "app".to_owned(),
            target_id: Some(app),
            details: serde_json::json!({ "name": name }).to_string(),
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
