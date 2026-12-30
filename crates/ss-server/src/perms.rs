//! Answers whether a user may do something, in a channel or on the server.
//!
//! [`PermissionService`] keeps an [`ArcSwap`] snapshot of roles, grants, and
//! channel overrides. Handlers call [`PermissionService::reload`] after a
//! committed mutation so the next check sees it. DM handlers call
//! [`PermissionService::set_direct`] instead: roles and overrides never apply
//! to a DM, so its member list is all that changes, and a full reload would
//! read every role, channel and membership on the server. `Hello` still
//! records the role OR on the connection; command checks do not read that
//! copy.
//!
//! A bot account holds only the bits that are both granted by its roles and
//! in its live token's scopes, and never [`BOT_DENIED`]. The cap is applied
//! to every resolution here, so commands, visibility filters and channel
//! views all see the same, smaller set (T-080).

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use arc_swap::ArcSwap;
use ss_core::{ChannelKind, Id, PermissionOverride, Permissions};

use crate::db::{self, EVERYONE_ROLE_ID, apps, bots, channels, roles};

/// Bits a bot never holds, whatever its roles and scopes: bots do not join
/// voice in v1.
pub const BOT_DENIED: Permissions = Permissions::CONNECT
    .union(Permissions::SPEAK)
    .union(Permissions::STREAM);

/// Why a permission check failed.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum AccessError {
    /// The user does not hold the bit.
    #[error("forbidden")]
    Forbidden,
    /// The channel is missing or soft-deleted.
    #[error("not found")]
    NotFound,
}

/// Cached roles, grants, and channel overrides for one process.
pub struct PermissionService {
    pool: Arc<db::Pool>,
    cache: ArcSwap<Snapshot>,
    patches: parking_lot::Mutex<Patches>,
    /// Woken when a reload has stored what it read.
    changes: tokio::sync::watch::Sender<()>,
}

/// Orders the stores of reloads in flight and holds the DM patches they must
/// re-apply. A reload reads the database without a lock, so two hazards
/// remain when it stores, and both are settled under this lock:
///
/// - A reload that began earlier may finish later. Its read can predate a
///   commit that a newer reload already stored, and storing it would give a
///   demoted member their old permissions until the next reload. Each reload
///   takes a ticket when it begins, and one whose ticket is older than the
///   snapshot already stored drops what it read.
/// - A DM change committed and patched after a reload's read began would be
///   overwritten when that reload stores, and a member who left would regain
///   access. The reload re-applies those patches.
///
/// Every store goes through this lock; the database read does not.
#[derive(Default)]
struct Patches {
    /// Tickets handed to reloads, in the order they began.
    tickets: u64,
    /// Ticket of the reload whose read is in the cache. Zero is `open`.
    stored: u64,
    /// Bumped by every [`PermissionService::set_direct`].
    generation: u64,
    /// Reloads in flight, by the generation they started at.
    active: std::collections::BTreeMap<u64, usize>,
    /// Patches newer than the oldest reload in flight, in order.
    log: Vec<(u64, Id, Arc<ChannelView>)>,
}

#[derive(Clone, Copy)]
struct RoleView {
    permissions: Permissions,
    position: i64,
}

/// A single proposed exception. Channel managers preview against saved assignments.
#[derive(Clone, Copy)]
pub(crate) struct DraftRule {
    pub channel: Id,
    pub role: Id,
    pub rule: PermissionOverride,
}

pub(crate) struct RoomPreview {
    pub current: Permissions,
    pub proposed: Permissions,
    pub invite_required: bool,
    pub rules: Vec<(Id, PermissionOverride)>,
}

#[derive(Clone)]
struct ChannelView {
    /// Set on the chat beside an app. One without it is closed to everyone.
    app: Option<AppRoom>,
    invited: Option<HashSet<Id>>,
    admins: HashSet<Id>,
    kind: ChannelKind,
    members: HashSet<Id>,
    overrides: HashMap<Id, PermissionOverride>,
}

/// Who may read the chat beside an app.
#[derive(Clone)]
pub(crate) struct AppRoom {
    /// The roles that may use the app. `None` is everyone.
    pub only_for: Option<Vec<Id>>,
    /// Until then only for its members.
    pub opens: i64,
}

impl Patches {
    /// Deregisters one reload that started at `generation`, then forgets
    /// patches no remaining reload needs.
    fn release(&mut self, generation: u64) {
        if let Some(count) = self.active.get_mut(&generation) {
            *count -= 1;
            if *count == 0 {
                self.active.remove(&generation);
            }
        }
        match self.active.keys().next().copied() {
            Some(oldest) => self.log.retain(|(patched, ..)| *patched > oldest),
            None => self.log.clear(),
        }
    }
}

/// A reload in flight, registered at the patch generation it started at.
///
/// Reloads run inside command tasks, which are aborted when their connection
/// drops. Dropping this guard without [`PermissionService::finish_reload`]
/// still deregisters the reload, so an abandoned read cannot keep the patch
/// log growing for the life of the process.
struct ReloadStart<'a> {
    service: &'a PermissionService,
    /// Orders this reload against the others; see [`Patches`].
    ticket: u64,
    generation: u64,
    finished: bool,
}

impl Drop for ReloadStart<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.service.patches.lock().release(self.generation);
        }
    }
}

/// Roles and grants are shared, and each channel is its own allocation, so
/// [`PermissionService::set_direct`] copies pointers rather than the whole
/// snapshot.
#[derive(Clone)]
struct Snapshot {
    /// For its clock: a chat beside an app opens at a time.
    pool: Arc<db::Pool>,
    roles: Arc<HashMap<Id, RoleView>>,
    grants: Arc<HashMap<Id, Vec<Id>>>,
    channels: HashMap<Id, Arc<ChannelView>>,
    /// Every bot account, with its live token's id and scopes.
    bots: Arc<HashMap<Id, Option<(Id, Permissions)>>>,
}

impl PermissionService {
    /// Loads the snapshot from `pool`.
    pub async fn open(pool: Arc<db::Pool>) -> Result<Self, db::Error> {
        let snapshot = load(&pool).await?;
        Ok(Self {
            pool,
            cache: ArcSwap::from_pointee(snapshot),
            patches: parking_lot::Mutex::new(Patches::default()),
            changes: tokio::sync::watch::Sender::new(()),
        })
    }

    /// The database the snapshot was loaded from.
    pub(crate) fn pool(&self) -> &db::Pool {
        &self.pool
    }

    /// Replaces the snapshot. Call this after a role or override commit.
    ///
    /// Reloads may overlap (every `Hello` reloads too). The snapshot a call
    /// leaves is never older than its own read: a reload that began before
    /// this one and finishes after it does not replace it.
    pub async fn reload(&self) -> Result<(), db::Error> {
        let started = self.begin_reload();
        let snapshot = load(&self.pool).await;
        self.finish_reload(started, snapshot)
    }

    fn begin_reload(&self) -> ReloadStart<'_> {
        let mut patches = self.patches.lock();
        patches.tickets += 1;
        let ticket = patches.tickets;
        let generation = patches.generation;
        *patches.active.entry(generation).or_default() += 1;
        ReloadStart {
            service: self,
            ticket,
            generation,
            finished: false,
        }
    }

    /// Stores a loaded snapshot with every DM patch made since its read
    /// began applied on top, unless a reload that began later has already
    /// stored, then forgets patches no reload still needs.
    fn finish_reload(
        &self,
        mut started: ReloadStart<'_>,
        snapshot: Result<Snapshot, db::Error>,
    ) -> Result<(), db::Error> {
        started.finished = true;
        let mut patches = self.patches.lock();
        let result = snapshot.map(|mut snapshot| {
            // The cache already holds a read that began after this one.
            if started.ticket < patches.stored {
                return;
            }
            for (generation, channel, view) in &patches.log {
                if *generation > started.generation {
                    snapshot.channels.insert(*channel, Arc::clone(view));
                }
            }
            self.cache.store(Arc::new(snapshot));
            patches.stored = started.ticket;
            self.changes.send_replace(());
        });
        patches.release(started.generation);
        result
    }

    /// Records the current members of DM `channel` without reloading. Call
    /// it after committing a DM create, add, or leave. A reload whose read
    /// began before this call re-applies it when it stores.
    pub fn set_direct(&self, channel: Id, kind: ChannelKind, members: &[Id]) {
        self.patch(channel, kind, members, None);
    }

    /// As [`Self::set_direct`], for the chat beside an app.
    pub(crate) fn set_app_chat(&self, channel: Id, members: &[Id], app: AppRoom) {
        self.patch(channel, ChannelKind::App, members, Some(app));
    }

    /// Whether this is the chat beside an app.
    pub(crate) fn is_app_chat(&self, channel: Id) -> bool {
        self.cache
            .load()
            .channels
            .get(&channel)
            .is_some_and(|view| view.kind == ChannelKind::App)
    }

    fn patch(&self, channel: Id, kind: ChannelKind, members: &[Id], app: Option<AppRoom>) {
        let view = Arc::new(ChannelView {
            app,
            kind,
            invited: None,
            admins: HashSet::new(),
            members: members.iter().copied().collect(),
            overrides: HashMap::new(),
        });
        let mut patches = self.patches.lock();
        patches.generation += 1;
        if !patches.active.is_empty() {
            let generation = patches.generation;
            patches.log.push((generation, channel, Arc::clone(&view)));
        }
        let mut next = Snapshot::clone(&self.cache.load());
        next.channels.insert(channel, view);
        self.cache.store(Arc::new(next));
    }

    /// Personal administration is independent of permission overrides and never applies to DMs.
    #[must_use]
    pub fn can_manage_room(&self, user: Id, channel: Id) -> bool {
        self.cache.load().can_manage_room(user, channel)
    }

    /// Private-room admission is independent of the existing role overrides.
    #[must_use]
    pub fn invite_only(&self, channel: Id) -> bool {
        self.cache
            .load()
            .channels
            .get(&channel)
            .is_some_and(|room| room.invited.is_some())
    }

    /// Individual invitations and implicit administrative admissions for the room editor.
    #[must_use]
    pub fn room_access(
        &self,
        actor: Id,
        channel: Id,
        members: &[Id],
    ) -> Option<(Vec<Id>, Vec<Id>)> {
        let snapshot = self.cache.load();
        if !snapshot.can_manage_room(actor, channel) {
            return None;
        }
        let room = snapshot.channels.get(&channel)?;
        let invitations = room.invited.as_ref()?;
        let mut invited = Vec::new();
        let mut administrators = Vec::new();
        for &member in members {
            if room.admins.contains(&member) || snapshot.is_administrator(member) {
                administrators.push(member);
            } else if invitations.contains(&member) {
                invited.push(member);
            }
        }
        Some((invited, administrators))
    }

    /// Explicit appointments for the server-wide manager's room settings.
    #[must_use]
    pub fn room_admins(&self, channel: Id) -> Vec<Id> {
        let snapshot = self.cache.load();
        let mut admins: Vec<_> = snapshot
            .channels
            .get(&channel)
            .into_iter()
            .flat_map(|room| room.admins.iter().copied())
            .collect();
        admins.sort_unstable();
        admins
    }

    /// Members of a live DM, ordered by id. `None` for a guild channel or a
    /// missing one.
    #[must_use]
    pub fn direct_members(&self, channel: Id) -> Option<Vec<Id>> {
        let snapshot = self.cache.load();
        let view = snapshot.channels.get(&channel)?;
        if !view.kind.is_direct() {
            return None;
        }
        let mut members: Vec<Id> = view.members.iter().copied().collect();
        members.sort_unstable();
        Some(members)
    }

    /// Whether `user` holds `permission` on the server, or in `channel`.
    ///
    /// `channel == None` is the OR of the user's roles, with `@everyone`
    /// included, and [`Permissions::all`] when a role has `ADMINISTRATOR`.
    /// A missing or soft-deleted channel is [`AccessError::NotFound`].
    pub fn check(
        &self,
        user: Id,
        channel: Option<Id>,
        permission: Permissions,
    ) -> Result<(), AccessError> {
        let snapshot = self.cache.load();
        let held = match channel {
            Some(id) => snapshot.channel_permissions(user, id)?,
            None => snapshot.server_permissions(user),
        };
        if held.contains(permission) {
            Ok(())
        } else {
            Err(AccessError::Forbidden)
        }
    }

    /// Resolved permissions for a user in a channel, including overrides.
    pub fn channel_permissions(&self, user: Id, channel: Id) -> Result<Permissions, AccessError> {
        self.cache.load().channel_permissions(user, channel)
    }

    /// Highest role position `user` holds. `@everyone` counts.
    #[must_use]
    pub fn highest_role_position(&self, user: Id) -> i64 {
        self.cache.load().highest(user)
    }

    /// Whether `actor` may change `target`.
    ///
    /// An `ADMINISTRATOR` always may, and nobody else may change an
    /// administrator, whatever the role positions. There is no separate
    /// owner: the owner holds the seeded Admin role like any other
    /// administrator, and the operator CLI is the recovery path. Otherwise
    /// the actor's highest role must strictly outrank the target's.
    #[must_use]
    pub fn can_act_on(&self, actor: Id, target: Id) -> bool {
        let snapshot = self.cache.load();
        if snapshot.is_administrator(actor) {
            return true;
        }
        if snapshot.is_administrator(target) {
            return false;
        }
        Permissions::hierarchy_allows(snapshot.highest(actor), snapshot.highest(target))
    }

    /// Text moderation never targets a fellow administrator, even for the
    /// seeded Admin role. Use one snapshot for authority and role ordering.
    #[must_use]
    pub(crate) fn can_time_out(&self, actor: Id, target: Id) -> bool {
        let snapshot = self.cache.load();
        let permissions = snapshot.server_permissions(actor);
        actor != target
            && permissions.contains(Permissions::TIMEOUT_MEMBERS)
            && !snapshot.is_administrator(target)
            && (permissions.contains(Permissions::ADMINISTRATOR)
                || Permissions::hierarchy_allows(snapshot.highest(actor), snapshot.highest(target)))
    }

    /// Whether `actor` may move `target` between voice channels.
    ///
    /// Looser than [`Self::can_act_on`]: a mover reaches members whose
    /// highest role is at their own level or below, so moderators with the
    /// same role can sort each other's rooms. The administrator rules are the
    /// same: an administrator moves anyone, and nobody else moves an
    /// administrator. Moving yourself is a join, not a move.
    #[must_use]
    pub fn can_move(&self, actor: Id, target: Id) -> bool {
        let snapshot = self.cache.load();
        if snapshot.is_administrator(actor) {
            return true;
        }
        if snapshot.is_administrator(target) {
            return false;
        }
        Permissions::hierarchy_reaches(snapshot.highest(actor), snapshot.highest(target))
    }

    /// Whether `user` holds every bit of `permissions` on the server, or in
    /// `channel` after overrides. An empty set always holds.
    #[must_use]
    pub fn holds(&self, user: Id, channel: Option<Id>, permissions: Permissions) -> bool {
        permissions.is_empty() || self.check(user, channel, permissions).is_ok()
    }

    /// Whether `user` holds `ADMINISTRATOR` through a role.
    #[must_use]
    pub fn is_administrator(&self, user: Id) -> bool {
        self.cache.load().is_administrator(user)
    }

    /// Changes each time roles, or who holds them, may have.
    pub(crate) fn changes(&self) -> tokio::sync::watch::Receiver<()> {
        self.changes.subscribe()
    }

    /// Whether `user` holds one of `roles`.
    pub(crate) fn has_role(&self, user: Id, roles: &[Id]) -> bool {
        let held = self.cache.load().role_ids(user);
        roles.iter().any(|role| held.contains(role))
    }

    /// Whether `user` is a bot account.
    #[must_use]
    pub fn is_bot(&self, user: Id) -> bool {
        self.cache.load().bots.contains_key(&user)
    }

    /// Channel kinds that accept this account's chat commands and uploads.
    /// View, send and file permissions still apply. Bots keep their existing
    /// text destinations and webhooks have a separate text-only check.
    pub(crate) fn supports_chat(&self, user: Id, kind: ChannelKind) -> bool {
        matches!(
            kind,
            ChannelKind::Text | ChannelKind::Dm | ChannelKind::GroupDm
        ) || (matches!(kind, ChannelKind::Voice | ChannelKind::App) && !self.is_bot(user))
    }

    /// Editor metadata is private to signed-in human managers.
    pub(crate) fn can_see_settings_editor(&self, user: Id) -> bool {
        !self.is_bot(user) && self.check(user, None, Permissions::MANAGE_SERVER).is_ok()
    }

    /// Every bot account in the snapshot.
    #[must_use]
    pub fn bot_ids(&self) -> Vec<Id> {
        self.cache.load().bots.keys().copied().collect()
    }

    /// The live token this snapshot caps bot `user` by. A caller signed in
    /// with another token must reload first: the operator CLI changes tokens
    /// from another process.
    #[must_use]
    pub fn bot_token(&self, user: Id) -> Option<Id> {
        self.cache
            .load()
            .bots
            .get(&user)
            .copied()
            .flatten()
            .map(|(token, _)| token)
    }

    /// A bot's live token scopes (empty with no live token), or `None` for a
    /// member. Unlike [`Self::check`], this is the scope set itself, for a
    /// rule that needs a scope even where no role bit is needed.
    #[must_use]
    pub fn bot_scopes(&self, user: Id) -> Option<Permissions> {
        self.cache
            .load()
            .bots
            .get(&user)
            .map(|live| live.map_or(Permissions::empty(), |(_, scopes)| scopes))
    }

    /// Channels `user` can see. Direct channels require membership.
    /// Soft-deleted channels are omitted.
    #[must_use]
    pub fn visible_channels(&self, user: Id) -> HashSet<Id> {
        let snapshot = self.cache.load();
        snapshot
            .channels
            .keys()
            .copied()
            .filter(|id| {
                snapshot
                    .channel_permissions(user, *id)
                    .is_ok_and(|permissions| permissions.contains(Permissions::VIEW_CHANNEL))
            })
            .collect()
    }

    /// Resolve both versions against one snapshot and filter by the actor's
    /// actual visibility before considering any draft, even a grant of Admin.
    pub(crate) fn preview_roles(
        &self,
        actor: Id,
        user: Id,
        mut ids: Vec<Id>,
        proposed: Option<DraftRule>,
    ) -> Result<(Permissions, HashMap<Id, RoomPreview>), AccessError> {
        let snapshot = self.cache.load();
        let authority = snapshot.server_permissions(actor);
        let current = snapshot.role_ids(user);
        if let Some(change) = proposed {
            if !authority.contains(Permissions::MANAGE_CHANNELS)
                || !snapshot.roles.contains_key(&change.role)
            {
                return Err(AccessError::Forbidden);
            }
            ids.clone_from(&current);
        } else {
            if !authority.contains(Permissions::MANAGE_ROLES)
                || ids.iter().any(|id| !snapshot.roles.contains_key(id))
            {
                return Err(AccessError::Forbidden);
            }
            snapshot.order_roles(&mut ids);
        }
        let server = snapshot.resolve_server(user, &ids);
        let mut rooms = HashMap::new();
        for (id, view) in &snapshot.channels {
            if proposed.is_some_and(|change| change.channel != *id)
                || !matches!(view.kind, ChannelKind::Text | ChannelKind::Voice)
                || !snapshot
                    .channel_permissions(actor, *id)
                    .is_ok_and(|held| held.contains(Permissions::VIEW_CHANNEL))
            {
                continue;
            }
            let before = snapshot.resolve_channel(user, view, &current);
            let mut draft;
            let room = if let Some(change) = proposed {
                draft = view.as_ref().clone();
                draft.overrides.insert(change.role, change.rule);
                &draft
            } else {
                view.as_ref()
            };
            let after = snapshot.resolve_channel(user, room, &ids);
            let invite_required = matches!(after, Err(AccessError::NotFound));
            let rules = if invite_required || server.contains(Permissions::ADMINISTRATOR) {
                Vec::new()
            } else {
                room.relevant_rules(&ids)
            };
            rooms.insert(
                *id,
                RoomPreview {
                    current: visible_mask(before),
                    proposed: visible_mask(after),
                    invite_required,
                    rules,
                },
            );
        }
        if proposed.is_some() && rooms.is_empty() {
            return Err(AccessError::Forbidden);
        }
        Ok((server, rooms))
    }
}

/// A room this member can't see confers no actions, regardless of other grants.
fn visible_mask(result: Result<Permissions, AccessError>) -> Permissions {
    result
        .ok()
        .filter(|held| held.contains(Permissions::VIEW_CHANNEL))
        .unwrap_or(Permissions::empty())
}

impl ChannelView {
    /// Keep the highest allow and deny per displayed capability. That is
    /// enough to explain precedence and bounds the reply even for a member
    /// with every role in every channel.
    fn relevant_rules(&self, ids: &[Id]) -> Vec<(Id, PermissionOverride)> {
        let displayed = Permissions::VIEW_CHANNEL
            | Permissions::SEND_MESSAGES
            | Permissions::ATTACH_FILES
            | Permissions::MENTION_EVERYONE
            | Permissions::ADD_REACTIONS
            | Permissions::CONNECT
            | Permissions::SPEAK
            | Permissions::STREAM
            | Permissions::MANAGE_MESSAGES;
        let mut allows = displayed;
        let mut denies = displayed;
        let mut rules = Vec::new();
        for id in ids.iter().rev() {
            let Some(rule) = self.overrides.get(id) else {
                continue;
            };
            let allow = rule.allow & allows;
            let deny = rule.deny.difference(rule.allow) & denies;
            if !(allow | deny).is_empty() {
                rules.push((*id, PermissionOverride::new(allow, deny)));
                allows.remove(allow);
                denies.remove(deny);
            }
        }
        rules.reverse();
        rules
    }
}

impl Snapshot {
    fn can_manage_room(&self, user: Id, channel: Id) -> bool {
        let Some(room) = self.channels.get(&channel) else {
            return false;
        };
        matches!(room.kind, ChannelKind::Text | ChannelKind::Voice)
            && (room.admins.contains(&user) && !self.bots.contains_key(&user)
                || self
                    .server_permissions(user)
                    .contains(Permissions::MANAGE_CHANNELS))
            && self
                .channel_permissions(user, channel)
                .is_ok_and(|p| p.contains(Permissions::VIEW_CHANNEL))
    }

    fn role_ids(&self, user: Id) -> Vec<Id> {
        let mut ids = self.grants.get(&user).cloned().unwrap_or_default();
        self.order_roles(&mut ids);
        ids
    }

    fn order_roles(&self, ids: &mut Vec<Id>) {
        if !ids.contains(&EVERYONE_ROLE_ID) {
            ids.push(EVERYONE_ROLE_ID);
        }
        ids.retain(|id| self.roles.contains_key(id));
        ids.sort_by_key(|id| {
            let position = self.roles.get(id).map_or(0, |role| role.position);
            (position, *id)
        });
        ids.dedup();
    }

    fn server_permissions(&self, user: Id) -> Permissions {
        self.resolve_server(user, &self.role_ids(user))
    }

    fn resolve_server(&self, user: Id, ids: &[Id]) -> Permissions {
        let mut base = Permissions::empty();
        for id in ids {
            if let Some(role) = self.roles.get(id) {
                base = base.union(role.permissions);
            }
        }
        let held = if base.contains(Permissions::ADMINISTRATOR) {
            Permissions::all()
        } else {
            base
        };
        self.cap(user, held)
    }

    /// A bot's resolved bits, limited by its token's scopes. Administrator
    /// survives only when both grant it, and then still not voice.
    fn cap(&self, user: Id, held: Permissions) -> Permissions {
        let Some(live) = self.bots.get(&user) else {
            return held;
        };
        let scopes = live.map_or(Permissions::empty(), |(_, scopes)| scopes);
        let capped = held.intersection(scopes);
        if capped.contains(Permissions::ADMINISTRATOR) {
            Permissions::all().difference(BOT_DENIED)
        } else {
            capped.difference(BOT_DENIED)
        }
    }

    fn is_administrator(&self, user: Id) -> bool {
        self.server_permissions(user)
            .contains(Permissions::ADMINISTRATOR)
    }

    fn highest(&self, user: Id) -> i64 {
        self.role_ids(user)
            .into_iter()
            .filter_map(|id| self.roles.get(&id).map(|role| role.position))
            .max()
            .unwrap_or(0)
    }

    fn channel_permissions(&self, user: Id, channel: Id) -> Result<Permissions, AccessError> {
        let view = self.channels.get(&channel).ok_or(AccessError::NotFound)?;
        self.resolve_channel(user, view, &self.role_ids(user))
    }

    fn resolve_channel(
        &self,
        user: Id,
        view: &ChannelView,
        ids: &[Id],
    ) -> Result<Permissions, AccessError> {
        if view.kind == ChannelKind::App {
            return self.resolve_app(user, view, ids);
        }
        if view
            .invited
            .as_ref()
            .is_some_and(|invited| !invited.contains(&user))
            && !view.admins.contains(&user)
            && !self
                .resolve_server(user, ids)
                .contains(Permissions::ADMINISTRATOR)
        {
            return Err(AccessError::NotFound);
        }
        let role_permissions = ids
            .iter()
            .filter_map(|id| self.roles.get(id).map(|role| role.permissions));
        let overrides = ids.iter().map(|id| {
            view.overrides
                .get(id)
                .copied()
                .unwrap_or_else(empty_override)
        });
        Ok(self.cap(
            user,
            Permissions::resolve(
                role_permissions,
                overrides,
                view.kind,
                view.members.contains(&user),
            ),
        ))
    }
}

impl Snapshot {
    /// The chat beside an app follows the seal of what the app keeps. No role
    /// opens it, not even an administrator's.
    fn resolve_app(
        &self,
        user: Id,
        view: &ChannelView,
        ids: &[Id],
    ) -> Result<Permissions, AccessError> {
        let app = view.app.as_ref().ok_or(AccessError::NotFound)?;
        let may_use = !self.bots.contains_key(&user)
            && app
                .only_for
                .as_ref()
                .is_none_or(|roles| roles.iter().any(|role| ids.contains(role)));
        let sees = view.members.contains(&user) || self.pool.now().as_millis() >= app.opens;
        if !may_use || !sees {
            return Err(AccessError::NotFound);
        }
        // Someone who moderates can take away what they can read.
        let moderates = self
            .resolve_server(user, ids)
            .intersection(Permissions::MANAGE_MESSAGES);
        Ok(Permissions::DIRECT_MESSAGE.union(moderates))
    }
}

const fn empty_override() -> PermissionOverride {
    PermissionOverride::new(Permissions::empty(), Permissions::empty())
}

async fn load(pool: &Arc<db::Pool>) -> Result<Snapshot, db::Error> {
    use sqlx::Connection;
    let mut reader = pool.read().await?;
    let mut conn = reader.begin().await?;
    let listed = roles::list(&mut conn).await?;
    let mut role_views = HashMap::with_capacity(listed.len());
    for role in listed {
        role_views.insert(
            role.id,
            RoleView {
                permissions: role.permissions,
                position: role.position,
            },
        );
    }
    let mut grants: HashMap<Id, Vec<Id>> = HashMap::new();
    for (user_id, role_id) in roles::grants(&mut conn).await? {
        grants.entry(user_id).or_default().push(role_id);
    }
    let mut channel_views = HashMap::new();
    for channel in channels::list(&mut conn).await? {
        channel_views.insert(
            channel.id,
            ChannelView {
                app: None,
                kind: channel.kind,
                invited: None,
                admins: HashSet::new(),
                members: HashSet::new(),
                overrides: HashMap::new(),
            },
        );
    }
    let mut only_for = HashMap::new();
    for (channel, app, opens) in channels::app_chats(&mut conn).await? {
        if let std::collections::hash_map::Entry::Vacant(roles) = only_for.entry(app) {
            let row = apps::get(&mut conn, app)
                .await?
                .ok_or(db::Error::NotFound)?;
            roles.insert(row.only_for);
        }
        if let Some(view) = channel_views.get_mut(&channel) {
            view.app = Some(AppRoom {
                only_for: only_for[&app].clone(),
                opens,
            });
        }
    }
    for (channel, user) in channels::private_grants(&mut conn).await? {
        if let Some(view) = channel_views.get_mut(&channel) {
            view.invited.get_or_insert_with(HashSet::new).extend(user);
        }
    }
    for (channel_id, user_id) in channels::memberships(&mut conn).await? {
        if let Some(view) = channel_views.get_mut(&channel_id) {
            view.members.insert(user_id);
        }
    }
    for (channel, user) in channels::administrator_grants(&mut conn).await? {
        if let Some(view) = channel_views.get_mut(&channel) {
            view.admins.insert(user);
        }
    }
    for row in channels::list_overrides(&mut conn).await? {
        if let Some(view) = channel_views.get_mut(&row.channel_id) {
            view.overrides
                .insert(row.role_id, PermissionOverride::new(row.allow, row.deny));
        }
    }
    let bot_scopes = bots::scopes(&mut conn).await?.into_iter().collect();
    conn.commit().await?;
    Ok(Snapshot {
        pool: Arc::clone(pool),
        roles: Arc::new(role_views),
        grants: Arc::new(grants),
        bots: Arc::new(bot_scopes),
        channels: channel_views
            .into_iter()
            .map(|(id, view)| (id, Arc::new(view)))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ss_core::{ChannelKind, Id, Permissions};

    use super::{PermissionService, load};
    use crate::db::{self, NewChannel, NewRole, channels, roles, testing};

    #[tokio::test]
    async fn a_reload_that_read_before_a_dm_leave_does_not_restore_access() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("perms.db")).await.unwrap());
        let (ada, bea, cyd) = {
            let mut conn = pool.write().await;
            (
                testing::user(&mut conn, 1).await.id,
                testing::user(&mut conn, 2).await.id,
                testing::user(&mut conn, 3).await.id,
            )
        };
        let group = Id::generate();
        {
            let mut conn = pool.write().await;
            channels::insert(
                &mut conn,
                NewChannel {
                    id: group,
                    kind: ChannelKind::GroupDm,
                    name: String::new(),
                    topic: None,
                    parent_id: None,
                    position: 0,
                    voice_profile: None,
                    voice_bitrate: None,
                    user_limit: None,
                    created_by: ada,
                },
            )
            .await
            .unwrap();
            for member in [ada, bea, cyd] {
                channels::add_member(&mut conn, group, member)
                    .await
                    .unwrap();
            }
        }
        let perms = PermissionService::open(Arc::clone(&pool)).await.unwrap();
        let view = |user| {
            perms
                .check(user, Some(group), Permissions::VIEW_CHANNEL)
                .is_ok()
        };
        assert!(view(bea));

        // A reload (say, from someone's Hello) reads while Bea is a member...
        let started = perms.begin_reload();
        let stale = load(&pool).await;
        // ...Bea leaves and the handler patches the snapshot...
        {
            let mut conn = pool.write().await;
            channels::remove_member(&mut conn, group, bea)
                .await
                .unwrap();
        }
        perms.set_direct(group, ChannelKind::GroupDm, &[ada, cyd]);
        assert!(!view(bea));
        // ...and only then does the reload store what it read.
        perms.finish_reload(started, stale).unwrap();
        assert!(
            !view(bea),
            "a stale reload gave a departed member access back"
        );
        assert!(view(ada) && view(cyd));
    }

    #[tokio::test]
    async fn an_older_reload_never_replaces_a_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("perms.db")).await.unwrap());
        let (ada, role) = {
            let mut conn = pool.write().await;
            let ada = testing::user(&mut conn, 1).await.id;
            let role = roles::insert(
                &mut conn,
                NewRole {
                    id: Id::generate(),
                    name: "Mods".into(),
                    color: None,
                    permissions: Permissions::MANAGE_CHANNELS,
                    position: 1,
                },
            )
            .await
            .unwrap();
            roles::assign(&mut conn, ada, role.id).await.unwrap();
            (ada, role.id)
        };
        let perms = PermissionService::open(Arc::clone(&pool)).await.unwrap();
        let manages = || perms.holds(ada, None, Permissions::MANAGE_CHANNELS);
        assert!(manages());

        // Someone's Hello starts a reload and reads while Ada is a moderator...
        let hello = perms.begin_reload();
        let stale = load(&pool).await;
        // ...an admin demotes her and the command reloads and stores...
        {
            let mut conn = pool.write().await;
            roles::unassign(&mut conn, ada, role).await.unwrap();
        }
        perms.reload().await.unwrap();
        assert!(!manages());
        // ...and only then does the Hello store what it read.
        perms.finish_reload(hello, stale).unwrap();
        assert!(
            !manages(),
            "an older reload restored the permissions of a demoted member"
        );
    }

    #[tokio::test]
    async fn an_abandoned_reload_does_not_keep_the_patch_log_growing() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("perms.db")).await.unwrap());
        let perms = PermissionService::open(Arc::clone(&pool)).await.unwrap();
        let group = Id::generate();

        // A reload whose command task is aborted during its read...
        let started = perms.begin_reload();
        perms.set_direct(group, ChannelKind::GroupDm, &[Id::generate()]);
        assert_eq!(perms.patches.lock().log.len(), 1);
        drop(started);
        // ...is deregistered, so later DM changes are not logged forever.
        for _ in 0..3 {
            perms.set_direct(group, ChannelKind::GroupDm, &[Id::generate()]);
        }
        {
            let patches = perms.patches.lock();
            assert!(
                patches.active.is_empty(),
                "the dropped reload stayed registered"
            );
            assert!(patches.log.is_empty(), "the patch log kept growing");
        }

        // A reload cancelled by a timeout while it reads behaves the same.
        let _ = tokio::time::timeout(std::time::Duration::ZERO, perms.reload()).await;
        perms.set_direct(group, ChannelKind::GroupDm, &[Id::generate()]);
        let patches = perms.patches.lock();
        assert!(patches.active.is_empty() && patches.log.is_empty());
    }
}
