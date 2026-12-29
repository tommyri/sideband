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

pub(crate) mod change;
mod item;
pub(crate) mod rounds;
pub(crate) mod rules;
pub(crate) mod watch;

use sqlx::SqliteConnection;
use ss_core::Id;

use crate::{
    db::{self, apps},
    perms::PermissionService,
};
use rules::{List, Rules, See};

/// An installed app with its rules read.
#[derive(Debug, Clone)]
pub(crate) struct App {
    pub id: Id,
    pub rules: Rules,
    /// The roles that may use it. `None` is everyone.
    only_for: Option<Vec<Id>>,
}

impl App {
    pub async fn load(conn: &mut SqliteConnection, id: Id) -> Result<Option<Self>, db::Error> {
        let Some(row) = apps::get(conn, id).await? else {
            return Ok(None);
        };
        let rules = rules::parse(&row.rules).map_err(|error| {
            tracing::error!(app = %id, %error, "an installed app has rules that can't be read");
            db::Error::Corrupt("app rules")
        })?;
        Ok(Some(Self {
            id,
            rules,
            only_for: row.only_for,
        }))
    }

    /// Whether `user` may use the app here. To anyone else it isn't there,
    /// also when they manage apps.
    pub fn may_use(&self, perms: &PermissionService, user: Id) -> bool {
        !perms.is_bot(user)
            && self
                .only_for
                .as_ref()
                .is_none_or(|roles| perms.has_role(user, roles))
    }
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
