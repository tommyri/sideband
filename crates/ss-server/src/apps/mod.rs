//! Data that an app's members share, with rules the server keeps
//! (#243, `docs/plan/notes/app-data.md`).
//!
//! The server never runs an app. [`rules`] reads what the app says about its
//! data, [`change`] saves what a member may save, and [`watch`] sends each
//! device what its member may see. All of them ask [`sees_others`], the only
//! place that decides whether someone sees an entry that isn't theirs.
//!
//! # How a seal holds
//!
//! A device gets the difference between what it was last sent and what its
//! member may see now. A hidden change makes no difference, so nothing is
//! sent, and what is sent can't depend on it. Numbers that would have a gap
//! where something is hidden stay on the server.
//!
//! No permission opens a seal, but whoever runs the server can read its
//! database.
//!
//! An app comes as one signed file, which [`file`] reads. [`update`] says what
//! a new version of it may change. [`post`] sends the message a round gets when
//! it is done.

pub(crate) mod change;
pub(crate) mod file;
mod item;
pub(crate) mod post;
pub(crate) mod rounds;
pub(crate) mod rules;
pub(crate) mod update;
pub(crate) mod watch;

use std::collections::HashSet;

use jiff::civil::Date;
use sqlx::SqliteConnection;
use ss_core::Id;

use crate::{
    db::{
        self,
        apps::{self, AppRow, Place},
    },
    perms::PermissionService,
};
use rounds::Rounds;
use rules::{List, Rules, See};

/// How long a removed app can be brought back.
pub(crate) const KEPT_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// An installed app with its rules read.
#[derive(Debug, Clone)]
pub(crate) struct App {
    pub id: Id,
    pub rules: Rules,
    /// The roles that may use it. `None` is everyone.
    pub only_for: Option<Vec<Id>>,
}

impl App {
    /// An app that is installed. A removed one isn't there.
    pub async fn load(conn: &mut SqliteConnection, id: Id) -> Result<Option<Self>, db::Error> {
        let row = apps::get(conn, id).await?;
        row.filter(|row| row.removed_at.is_none())
            .map(|row| Self::read(id, row))
            .transpose()
    }

    /// An app that is installed, or removed and still kept.
    pub async fn load_kept(conn: &mut SqliteConnection, id: Id) -> Result<Option<Self>, db::Error> {
        let row = apps::get(conn, id).await?;
        row.map(|row| Self::read(id, row)).transpose()
    }

    fn read(id: Id, row: AppRow) -> Result<Self, db::Error> {
        let rules = rules::parse(&row.rules).map_err(|error| {
            tracing::error!(app = %id, %error, "an installed app has rules that can't be read");
            db::Error::Corrupt("app rules")
        })?;
        Ok(Self {
            id,
            rules,
            only_for: row.only_for,
        })
    }

    /// Whether `user` may use the app here. To anyone else it isn't there,
    /// also when they manage apps.
    pub fn may_use(&self, perms: &PermissionService, user: Id) -> bool {
        may_use(perms, self.only_for.as_deref(), user)
    }
}

/// Whether `user` may use an app that only `only_for` may, or everyone.
pub(crate) fn may_use(perms: &PermissionService, only_for: Option<&[Id]>, user: Id) -> bool {
    !perms.is_bot(user) && only_for.is_none_or(|roles| perms.has_role(user, roles))
}

/// Rounds in which someone took part, to be waited for.
const WAITING_ROUNDS: i32 = 7;

/// Who took part in the rounds just before the one at `day` and can still do
/// so, ordered by id.
async fn regulars(
    conn: &mut SqliteConnection,
    perms: &PermissionService,
    app: &App,
    place: Place<'_>,
    (rounds, day): (&Rounds, Date),
    members: &HashSet<Id>,
) -> Result<Vec<Id>, db::Error> {
    let first = rounds::shift(day, -WAITING_ROUNDS * rounds.span()).to_string();
    let mut regulars = apps::earlier_adders(conn, place, &first).await?;
    regulars.retain(|user| members.contains(user) && app.may_use(perms, *user));
    Ok(regulars)
}

/// Whether a member sees what others have added to a list in one round. Their
/// own they always see. `closed` is whether that round has, and `added` whether
/// they have added something in it.
///
/// Nothing about the member's roles comes in here, on purpose.
pub(crate) fn sees_others(list: &List, closed: bool, added: bool) -> bool {
    match list.see {
        See::Everyone => true,
        See::Owner => false,
        See::Added => added || closed,
        See::Closed => closed,
    }
}

/// Whether everyone who sees an entry in `from` may know about the entry in
/// `to` that it points at, while the round of that one is still open.
/// Otherwise a visible entry would tell that a hidden one exists.
pub(crate) fn may_point(from: See, to: See, same_list: bool) -> bool {
    match (from, to) {
        (_, See::Everyone) | (See::Owner, _) | (See::Closed, See::Added | See::Closed) => true,
        (See::Added, See::Added) => same_list,
        _ => false,
    }
}
