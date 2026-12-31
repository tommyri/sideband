//! Authorization audit: every control command and HTTP route is classified,
//! and every classified handler reaches the checks its class demands.
//!
//! This reads the server's own source, so it is a lint, not a behavior test.
//! It fails when:
//!
//! - `ClientEnvelope` gains a command that [`COMMANDS`] does not list;
//! - a handler file gains a `Msg::X(..) =>` dispatch arm for a command that is
//!   not listed, or that [`COMMANDS`] says nothing handles yet;
//! - a listed handler no longer reaches `Permissions::BIT` plus a permission
//!   check call, or no longer reaches one of its guard calls;
//! - an HTTP route is added that [`ROUTES`] does not list, or a listed one
//!   stops reaching its checks.
//!
//! "Reaches" means the handler body, or any function in the same file it
//! calls, transitively. Strings and comments are stripped first, so a name
//! in a log message does not count as a check. Behavior is covered by the
//! table-driven tests in `permissions.rs` and the per-feature suites.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use syn::visit::Visit;

/// What a handler must reach.
#[derive(Clone, Copy)]
struct Policy {
    /// `Permissions::BIT` names. Non-empty also requires a check call.
    perms: &'static [&'static str],
    /// Calls or comparisons that scope the command (membership, ownership,
    /// role hierarchy, token checks).
    guards: &'static [&'static str],
    /// Why the command needs no permission bit. Required when `perms` is empty.
    reason: &'static str,
}

const fn perms(perms: &'static [&'static str]) -> Policy {
    Policy {
        perms,
        guards: &[],
        reason: "",
    }
}

const fn perms_and(perms: &'static [&'static str], guards: &'static [&'static str]) -> Policy {
    Policy {
        perms,
        guards,
        reason: "",
    }
}

const fn scoped(guards: &'static [&'static str], reason: &'static str) -> Policy {
    Policy {
        perms: &[],
        guards,
        reason,
    }
}

const fn open(reason: &'static str) -> Policy {
    Policy {
        perms: &[],
        guards: &[],
        reason,
    }
}

/// How one `ClientEnvelope` variant is handled.
enum Command {
    /// Answered before or outside handler dispatch.
    Transport(&'static str),
    /// Dispatched in the listed files, each with its own policy. A dispatch
    /// arm in any other file fails until it is classified here.
    Handled(&'static [(&'static str, Policy)]),
}

const CHANNEL_ADMIN: &[&str] = &["MANAGE_CHANNELS", "VIEW_CHANNEL"];

/// Guild channel commands: the bit, plus view on every channel touched.
const ROOM_COMMAND: Policy = perms_and(CHANNEL_ADMIN, &["ensure_visible(", "can_manage_room("]);
const CHANNEL_COMMAND: Policy = perms_and(CHANNEL_ADMIN, &["ensure_visible("]);

/// Checked before anything is read, and again under the writer lock.
const MANAGE_APPS: Policy = perms(&["MANAGE_APPS"]);

/// The manager check is in `handlers/apps.rs`, which the control commands use
/// too.
const APP_FILE: Policy = scoped(
    &["manager(", "may_manage("],
    "handlers/apps.rs checks MANAGE_APPS before the file is read, and again when it is saved",
);

/// Every `ClientEnvelope` variant, by message name.
const COMMANDS: &[(&str, Command)] = &[
    (
        "Hello",
        Command::Transport("authentication itself; connection.rs runs it before dispatch"),
    ),
    (
        "Ping",
        Command::Transport("keepalive answered inline; no state change"),
    ),
    (
        "GetConnectionStats",
        Command::Transport(
            "only the authenticated connection's counters, scoped by its connection ID in OUTBOUND",
        ),
    ),
    (
        "ListWelcomePage",
        Command::Transport(
            "connection-scoped sign-in continuation guarded by the pager in OUTBOUND",
        ),
    ),
    (
        "JoinVoice",
        Command::Handled(&[(
            "voice/session.rs",
            perms(&["VIEW_CHANNEL", "CONNECT", "SPEAK"]),
        )]),
    ),
    (
        "LeaveVoice",
        Command::Handled(&[(
            "voice/session.rs",
            open("only removes the caller's own connection from voice"),
        )]),
    ),
    (
        "SetVoiceState",
        Command::Handled(&[(
            "voice/session.rs",
            open("only changes the caller's own self-mute and self-deaf flags"),
        )]),
    ),
    (
        "SendMessage",
        Command::Handled(&[(
            "handlers/messages.rs",
            perms_and(
                &[
                    "VIEW_CHANNEL",
                    "SEND_MESSAGES",
                    "ATTACH_FILES",
                    "MENTION_EVERYONE",
                ],
                &[
                    "claimable_files(",
                    "require_no_timeout(",
                    "slow_mode_until(",
                ],
            ),
        )]),
    ),
    (
        "EditMessage",
        Command::Handled(&[(
            "handlers/messages.rs",
            perms_and(
                &["VIEW_CHANNEL", "MENTION_EVERYONE"],
                &["author_id != Some(actor)", "require_no_timeout("],
            ),
        )]),
    ),
    (
        "DeleteMessage",
        Command::Handled(&[(
            "handlers/messages.rs",
            perms_and(
                &["VIEW_CHANNEL", "MANAGE_MESSAGES"],
                &["author_id != Some(actor)"],
            ),
        )]),
    ),
    (
        "Typing",
        Command::Handled(&[(
            "handlers/messages.rs",
            perms_and(&["VIEW_CHANNEL", "SEND_MESSAGES"], &["require_no_timeout("]),
        )]),
    ),
    (
        "MarkRead",
        Command::Handled(&[("handlers/messages.rs", perms(&["VIEW_CHANNEL"]))]),
    ),
    (
        "SetTopicFollowed",
        Command::Handled(&[(
            "handlers/topics.rs",
            perms_and(&["VIEW_CHANNEL"], &["is_bot("]),
        )]),
    ),
    (
        "ListFollowedTopics",
        Command::Handled(&[("handlers/topics.rs", perms(&["VIEW_CHANNEL"]))]),
    ),
    (
        "WatchApp",
        Command::Handled(&[(
            "handlers/apps.rs",
            scoped(
                &["may_use("],
                "whoever installs an app chooses who can use it; the app's rules decide what \
                 they see, whatever permissions they have",
            ),
        )]),
    ),
    (
        "UnwatchApp",
        Command::Handled(&[(
            "handlers/apps.rs",
            open("only stops updates to the caller's own connection"),
        )]),
    ),
    (
        "ChangeApp",
        Command::Handled(&[(
            "handlers/apps.rs",
            perms_and(&["MANAGE_APPS"], &["may_use(", "require_no_timeout("]),
        )]),
    ),
    (
        "WatchApps",
        Command::Handled(&[(
            "handlers/apps.rs",
            scoped(
                &["is_bot("],
                "each member is told of the apps they can use; apps/watch.rs checks MANAGE_APPS \
                 for the rest",
            ),
        )]),
    ),
    (
        "SetAppAccess",
        Command::Handled(&[("handlers/apps.rs", MANAGE_APPS)]),
    ),
    (
        "RemoveApp",
        Command::Handled(&[("handlers/apps.rs", MANAGE_APPS)]),
    ),
    (
        "RestoreApp",
        Command::Handled(&[("handlers/apps.rs", MANAGE_APPS)]),
    ),
    (
        "DeleteApp",
        Command::Handled(&[("handlers/apps.rs", MANAGE_APPS)]),
    ),
    (
        "CreateDm",
        Command::Handled(&[(
            "handlers/dm.rs",
            scoped(
                &["participants(", "reachable(", "require_no_timeout("],
                "membership is the grant; disabled and banned users cannot be added",
            ),
        )]),
    ),
    (
        "LeaveDm",
        Command::Handled(&[(
            "handlers/dm.rs",
            scoped(
                &["membership("],
                "only removes the caller from a DM they are in",
            ),
        )]),
    ),
    (
        "AddDmMembers",
        Command::Handled(&[(
            "handlers/dm.rs",
            scoped(
                &["membership(", "created_by != actor", "require_no_timeout("],
                "only the group DM's creator may add people",
            ),
        )]),
    ),
    (
        "ListDms",
        Command::Handled(&[(
            "handlers/dm.rs",
            scoped(
                &["direct_page("],
                "lists only the caller's own conversations, by membership",
            ),
        )]),
    ),
    (
        "CreateWebhook",
        Command::Handled(&[("handlers/webhooks.rs", perms(&["MANAGE_SERVER"]))]),
    ),
    (
        "DeleteWebhook",
        Command::Handled(&[("handlers/webhooks.rs", perms(&["MANAGE_SERVER"]))]),
    ),
    (
        "CreateChannel",
        Command::Handled(&[(
            "handlers/channels.rs",
            perms_and(
                &["MANAGE_CHANNELS", "CREATE_CHANNELS", "VIEW_CHANNEL"],
                &["ensure_visible(", "set_admin("],
            ),
        )]),
    ),
    (
        "CreatePrivateChannel",
        Command::Handled(&[(
            "handlers/channels.rs",
            perms_and(
                &["MANAGE_CHANNELS", "CREATE_CHANNELS", "VIEW_CHANNEL"],
                &["ensure_visible(", "mark_private("],
            ),
        )]),
    ),
    (
        "SetRoomInvitation",
        Command::Handled(&[(
            "handlers/channels.rs",
            scoped(
                &[
                    "ensure_visible(",
                    "can_manage_room(",
                    "load_person(",
                    "set_invited(",
                ],
                "room managers may admit existing members",
            ),
        )]),
    ),
    (
        "UpdateChannel",
        Command::Handled(&[
            ("handlers/channels.rs", ROOM_COMMAND),
            (
                "handlers/dm.rs",
                scoped(&["membership("], "any member may rename their group DM"),
            ),
        ]),
    ),
    (
        "DeleteChannel",
        Command::Handled(&[("handlers/channels.rs", ROOM_COMMAND)]),
    ),
    (
        "SetChannelAdmin",
        Command::Handled(&[("handlers/channels.rs", CHANNEL_COMMAND)]),
    ),
    (
        "MoveChannel",
        Command::Handled(&[("handlers/channels.rs", CHANNEL_COMMAND)]),
    ),
    (
        "CreateInvite",
        Command::Handled(&[("handlers/moderation.rs", perms(&["CREATE_INVITES"]))]),
    ),
    (
        "RevokeInvite",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(
                &["CREATE_INVITES", "MANAGE_SERVER"],
                &["created_by == actor"],
            ),
        )]),
    ),
    (
        "SetMemberTimeout",
        Command::Handled(&[(
            "handlers/moderation.rs",
            scoped(
                &["can_time_out("],
                "TIMEOUT_MEMBERS, higher role and a non-admin target",
            ),
        )]),
    ),
    (
        "GetPostingStatus",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(&["VIEW_CHANNEL"], &["target != actor", "can_time_out("]),
        )]),
    ),
    (
        "KickUser",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(&["KICK_MEMBERS"], &["can_act_on("]),
        )]),
    ),
    (
        "BanUser",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(&["BAN_MEMBERS"], &["can_act_on(", "revoke_by_creator("]),
        )]),
    ),
    (
        "UnbanUser",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(&["BAN_MEMBERS"], &["can_act_on("]),
        )]),
    ),
    (
        "RemoveMemberDevice",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(&["ADMINISTRATOR"], &["can_act_on(", "seen_devices("]),
        )]),
    ),
    (
        "DeleteMember",
        Command::Handled(&[(
            "handlers/moderation.rs",
            perms_and(
                &["ADMINISTRATOR"],
                &["can_act_on(", "is_administrator(target)"],
            ),
        )]),
    ),
    (
        "MoveUser",
        Command::Handled(&[(
            "handlers/moderation.rs",
            // `Voice::move_member` checks the actor's view of both channels;
            // `visibility_follows_every_outbound_path` pins that side. A move
            // reaches equal roles, so it has its own hierarchy check.
            perms_and(&["MOVE_MEMBERS"], &["can_move(", "move_member(actor,"]),
        )]),
    ),
    (
        "ServerMuteUser",
        Command::Handled(&[(
            "voice/session.rs",
            perms_and(&["MUTE_MEMBERS"], &["can_act_on("]),
        )]),
    ),
    (
        "CreateRole",
        Command::Handled(&[(
            "handlers/roles.rs",
            perms_and(
                &["MANAGE_ROLES"],
                &[
                    "ensure_position(",
                    "ensure_admin_bits(",
                    "ensure_grantable(",
                ],
            ),
        )]),
    ),
    (
        "UpdateRole",
        Command::Handled(&[(
            "handlers/roles.rs",
            perms_and(
                &["MANAGE_ROLES"],
                &["ensure_can_edit(", "ensure_grantable(", "ADMIN_ROLE_ID"],
            ),
        )]),
    ),
    (
        "DeleteRole",
        Command::Handled(&[(
            "handlers/roles.rs",
            perms_and(&["MANAGE_ROLES"], &["ensure_can_edit(", "ADMIN_ROLE_ID"]),
        )]),
    ),
    (
        "MoveRole",
        Command::Handled(&[(
            "handlers/roles.rs",
            perms_and(&["MANAGE_ROLES"], &["ensure_can_edit("]),
        )]),
    ),
    (
        "SetUserRoles",
        Command::Handled(&[(
            "handlers/roles.rs",
            perms_and(
                &["MANAGE_ROLES"],
                &["can_act_on(", "ensure_can_edit(", "ensure_grantable("],
            ),
        )]),
    ),
    (
        "SetChannelOverride",
        Command::Handled(&[(
            "handlers/roles.rs",
            perms_and(
                &["MANAGE_CHANNELS", "VIEW_CHANNEL"],
                &[
                    "ensure_can_edit(",
                    "can_manage_room(",
                    "allow.difference(old_allow)",
                    "old_deny.difference(deny)",
                ],
            ),
        )]),
    ),
    (
        "UpdateProfile",
        Command::Handled(&[(
            "handlers/profile.rs",
            perms_and(&["CHANGE_NICKNAME"], &["owned_avatar("]),
        )]),
    ),
    (
        "SetPresence",
        Command::Handled(&[(
            "handlers/presence.rs",
            open("only changes the caller's own presence"),
        )]),
    ),
    (
        "StartStream",
        Command::Handled(&[(
            "media/streams.rs",
            perms_and(&["VIEW_CHANNEL", "STREAM"], &["seat("]),
        )]),
    ),
    (
        "PauseStream",
        Command::Handled(&[(
            "media/streams.rs",
            perms_and(
                &["VIEW_CHANNEL"],
                &[
                    "seat(",
                    "pause_track(",
                    "t.owner == conn",
                    "t.channel == channel",
                    "TrackKind::Screen",
                ],
            ),
        )]),
    ),
    (
        "StopStream",
        Command::Handled(&[(
            "media/streams.rs",
            scoped(
                &["owner == conn"],
                "removes only the caller's own publication; stays idempotent after \
                 permissions are lost",
            ),
        )]),
    ),
    (
        "SubscribeTrack",
        Command::Handled(&[("media/streams.rs", VIDEO_VIEWER)]),
    ),
    (
        "UnsubscribeTrack",
        Command::Handled(&[("media/streams.rs", VIDEO_VIEWER)]),
    ),
    (
        "RequestKeyframe",
        Command::Handled(&[("media/streams.rs", VIDEO_VIEWER)]),
    ),
    (
        "SetPreferredQuality",
        Command::Handled(&[("media/streams.rs", VIDEO_VIEWER)]),
    ),
    (
        "Logout",
        Command::Handled(&[(
            "auth/live.rs",
            scoped(
                &["caller.session, caller.user"],
                "deletes only the session that authenticated this connection",
            ),
        )]),
    ),
    (
        "ListSessions",
        Command::Handled(&[(
            "auth/live.rs",
            scoped(
                &["list_for_user(&mut conn, caller.user)"],
                "lists only the caller's own sessions",
            ),
        )]),
    ),
    (
        "RevokeSession",
        Command::Handled(&[(
            "auth/live.rs",
            scoped(
                &["delete_owned(&mut conn, target, caller.user)"],
                "deletes only a session of the caller's own account; another id is not found",
            ),
        )]),
    ),
    (
        "CreateBot",
        Command::Handled(&[("handlers/bots.rs", BOT_ISSUE)]),
    ),
    (
        "ResetBotToken",
        Command::Handled(&[(
            "handlers/bots.rs",
            perms_and(
                &["MANAGE_SERVER"],
                &[
                    "is_bot(actor)",
                    "holds(actor, None, scopes)",
                    "can_act_on(actor, bot.id)",
                ],
            ),
        )]),
    ),
    (
        "RevokeBotToken",
        Command::Handled(&[(
            "handlers/bots.rs",
            perms_and(
                &["MANAGE_SERVER"],
                &["is_bot(actor)", "can_act_on(actor, bot.id)"],
            ),
        )]),
    ),
    (
        "ListBots",
        Command::Handled(&[(
            "handlers/bots.rs",
            perms_and(&["MANAGE_SERVER"], &["is_bot(actor)"]),
        )]),
    ),
    (
        "ListEmoji",
        Command::Handled(&[(
            "handlers/emoji.rs",
            open("every signed-in member and bot may read the server's custom emoji set"),
        )]),
    ),
    (
        "DeleteEmoji",
        Command::Handled(&[(
            "handlers/emoji.rs",
            perms_and(&["MANAGE_EMOJI", "CREATE_EMOJI"], &["created_by != actor"]),
        )]),
    ),
    (
        "SetEmojiLimits",
        Command::Handled(&[("handlers/emoji.rs", perms(&["MANAGE_EMOJI"]))]),
    ),
    (
        "AddReaction",
        Command::Handled(&[(
            "handlers/reactions.rs",
            perms_and(
                &["VIEW_CHANNEL", "ADD_REACTIONS"],
                &["visible_message(", "require_no_timeout("],
            ),
        )]),
    ),
    (
        "RemoveReaction",
        // Own reactions only: the row is named by the actor's id, so no
        // permission can reach another member's reaction.
        Command::Handled(&[(
            "handlers/reactions.rs",
            perms_and(
                &["VIEW_CHANNEL"],
                &[
                    "visible_message(",
                    "reactions::delete(&mut tx, message_id, actor, &stored)",
                ],
            ),
        )]),
    ),
    (
        "ListReactions",
        Command::Handled(&[(
            "handlers/reactions.rs",
            perms_and(&["VIEW_CHANNEL"], &["visible_message("]),
        )]),
    ),
    (
        "GetReactionLimits",
        Command::Handled(&[(
            "handlers/reactions.rs",
            open("every signed-in member and bot may read the reaction limits"),
        )]),
    ),
    (
        "SetReactionLimits",
        Command::Handled(&[("handlers/reactions.rs", perms(&["MANAGE_SERVER"]))]),
    ),
    ("PinMessage", PIN),
    ("UnpinMessage", PIN),
];

const PIN: Command = Command::Handled(&[(
    "handlers/pins.rs",
    perms_and(&["VIEW_CHANNEL", "MANAGE_MESSAGES"], &["managed_message("]),
)]);

/// Bot creation: a member with `MANAGE_SERVER`, never a bot, and scopes
/// only from bits the issuer holds.
const BOT_ISSUE: Policy = perms_and(
    &["MANAGE_SERVER"],
    &["is_bot(actor)", "holds(actor, None, scopes)"],
);

/// A bot API action: the token is the credential, and the action runs the
/// same command handler as QUIC, capped by the token's scopes.
const BOT_ACTION: Policy = scoped(
    &["caller(", "bot_command("],
    "bot token; runs the QUIC command handler and its checks (connection/bots.rs)",
);

/// `webhook_settings_routes_check_the_manager` follows these into the handler.
const WEBHOOK_MANAGER: &str = "handlers/webhooks.rs checks MANAGE_SERVER";

/// Viewer-side video commands: a voice seat in the track's channel plus
/// `VIEW_CHANNEL` there; a publisher cannot subscribe to itself.
const VIDEO_VIEWER: Policy = perms_and(
    &["VIEW_CHANNEL"],
    &["seat(", "track.channel != channel", "track.owner == conn"],
);

// The shared settings guard checks the human manager. Channel visibility
// still limits individual files and uploader breakdowns.
const STORAGE_MANAGER: Policy = perms_and(
    &["VIEW_CHANNEL"],
    &["manager(", "require_manager(", "visible("],
);

/// Every HTTP route, by `(file, method, path)`.
const ROUTES: &[(&str, &str, &str, Policy)] = &[
    ("http/apps.rs", "post", "/api/v1/apps", APP_FILE),
    ("http/apps.rs", "post", "/api/v1/apps/check", APP_FILE),
    (
        "http/apps.rs",
        "post",
        "/api/v1/apps/{app_id}/check",
        APP_FILE,
    ),
    (
        "http/apps.rs",
        "put",
        "/api/v1/apps/{app_id}/file",
        APP_FILE,
    ),
    (
        "http/apps.rs",
        "get",
        "/api/v1/apps/{app_id}/file",
        scoped(
            &["caller(", ".file(user, app)"],
            "handlers/apps.rs gives it to those who can use the app or manage apps",
        ),
    ),
    (
        "http/server_settings/uploads.rs",
        "get",
        "/api/v1/server/storage",
        STORAGE_MANAGER,
    ),
    (
        "http/server_settings/uploads.rs",
        "get",
        "/api/v1/server/storage/files",
        STORAGE_MANAGER,
    ),
    (
        "http/server_settings/uploads.rs",
        "get",
        "/api/v1/server/storage/breakdown",
        STORAGE_MANAGER,
    ),
    (
        "http/server_settings/uploads.rs",
        "get",
        "/api/v1/server/storage/period",
        scoped(
            &["caller("],
            "effective upload period for the signed-in member's composer",
        ),
    ),
    (
        "http/server_settings/uploads.rs",
        "post",
        "/api/v1/server/storage/review",
        STORAGE_MANAGER,
    ),
    (
        "http/server_settings/uploads.rs",
        "post",
        "/api/v1/server/storage/apply",
        perms_and(
            &["VIEW_CHANNEL"],
            &[
                "manager(",
                "require_manager(",
                "visible(",
                "uploads::apply(",
            ],
        ),
    ),
    (
        "http/moderation_admin.rs",
        "get",
        "/api/v1/moderation/members",
        perms_and(&["KICK_MEMBERS", "BAN_MEMBERS"], &["caller("]),
    ),
    (
        "http/moderation_admin.rs",
        "get",
        "/api/v1/moderation/bans",
        perms_and(&["BAN_MEMBERS"], &["caller("]),
    ),
    (
        "http/moderation_admin.rs",
        "get",
        "/api/v1/moderation/devices",
        perms_and(&["ADMINISTRATOR"], &["caller("]),
    ),
    (
        "http/search.rs",
        "get",
        "/api/v1/search",
        perms_and(&["VIEW_CHANNEL"], &["caller(", "visible_channels("]),
    ),
    (
        "http/search.rs",
        "get",
        "/api/v1/recent-channels",
        perms_and(&["VIEW_CHANNEL"], &["caller(", "visible_channels("]),
    ),
    (
        "http/text_stats.rs",
        "get",
        "/api/v1/me/text-stats",
        scoped(
            &["caller(", "visible_channels("],
            "counts the caller's own messages, and what others did where they can see it",
        ),
    ),
    (
        "http/profile_devices.rs",
        "get",
        "/api/v1/me/profile-devices",
        scoped(
            &["caller(", "member_devices("],
            "active profile-device session's own membership only",
        ),
    ),
    (
        "http/profile_devices.rs",
        "post",
        "/api/v1/me/profile-devices/remove",
        scoped(
            &["caller(", "remove_member_device("],
            "active profile-device session's own membership only",
        ),
    ),
    (
        "http/pairing.rs",
        "post",
        "/api/v1/pairing/owner",
        scoped(
            &["authenticated(", "authorize(", "s.member == member"],
            "originating profile-device session only",
        ),
    ),
    (
        "http/pairing.rs",
        "post",
        "/api/v1/pairing/device",
        scoped(
            &["authorize(", "Sha256::digest(token)"],
            "unpredictable invitation slot and claim-specific delivery token",
        ),
    ),
    (
        "http/profile_sync.rs",
        "get",
        "/api/v1/profile-sync/status",
        scoped(
            &["caller(", "authorize(", "settings::offers_profile_sync("],
            "active profile-device session owns this relay row",
        ),
    ),
    (
        "http/profile_sync.rs",
        "get",
        "/api/v1/profile-sync/copy",
        scoped(
            &["caller(", "authorize(", "settings::offers_profile_sync("],
            "active profile-device session owns this relay row",
        ),
    ),
    (
        "http/profile_sync.rs",
        "delete",
        "/api/v1/profile-sync/copy",
        scoped(
            &[
                "caller(",
                "authorize(",
                "settings::offers_profile_sync(",
                "header::IF_MATCH",
            ],
            "active profile-device session owns this exact reviewed relay copy",
        ),
    ),
    (
        "http/profile_sync.rs",
        "put",
        "/api/v1/profile-sync/copy",
        scoped(
            &["caller(", "authorize(", "settings::offers_profile_sync("],
            "active profile-device session owns this relay row",
        ),
    ),
    (
        "http/profile_sync/stats.rs",
        "get",
        "/api/v1/profile-sync/stats",
        scoped(
            &["authenticated(", "authorize("],
            "active profile-device session owns these stats parts",
        ),
    ),
    (
        "http/profile_sync/stats.rs",
        "get",
        "/api/v1/profile-sync/stats/{part}",
        scoped(
            &["authenticated(", "authorize("],
            "active profile-device session owns these stats parts",
        ),
    ),
    (
        "http/profile_sync/stats.rs",
        "put",
        "/api/v1/profile-sync/stats/{part}",
        scoped(
            &["authenticated(", "authorize("],
            "active profile-device session owns these stats parts",
        ),
    ),
    (
        "http/profile_sync/stats.rs",
        "delete",
        "/api/v1/profile-sync/stats/{part}",
        scoped(
            &["authenticated(", "authorize(", "header::IF_MATCH"],
            "active profile-device session owns this exact stats part",
        ),
    ),
    (
        "http/server_settings/welcome.rs",
        "get",
        "/api/v1/server/welcome",
        perms_and(
            &["VIEW_CHANNEL"],
            &[
                "caller(",
                ".is_bot(",
                "snapshot(",
                "can_see_settings_editor(",
            ],
        ),
    ),
    (
        "http/server_settings/welcome.rs",
        "put",
        "/api/v1/server/welcome",
        // The parent module owns MANAGE_SERVER and the bearer session.
        // Require both the initial check and the recheck under the writer lock.
        perms_and(
            &["VIEW_CHANNEL"],
            &[
                "manager(",
                "require_manager(",
                "merge_shortcuts(",
                "validate_icon(",
            ],
        ),
    ),
    (
        "http/server_settings.rs",
        "get",
        "/api/v1/server/settings",
        perms_and(&["MANAGE_SERVER"], &["caller("]),
    ),
    (
        "http/server_settings.rs",
        "put",
        "/api/v1/server/settings",
        perms_and(&["MANAGE_SERVER"], &["caller("]),
    ),
    (
        "http/server_settings.rs",
        "get",
        "/api/v1/server/icon",
        scoped(
            &["settings::public_icon("],
            "current operator-published server icon only",
        ),
    ),
    (
        "http/server_settings.rs",
        "post",
        "/api/v1/server/icon",
        perms_and(&["MANAGE_SERVER"], &["caller("]),
    ),
    (
        "http/messages.rs",
        "get",
        "/api/v1/channels/{channel_id}/messages",
        perms_and(&["VIEW_CHANNEL"], &["caller("]),
    ),
    (
        "http/messages.rs",
        "get",
        "/api/v1/channels/{channel_id}/messages/around/{message_id}",
        perms_and(&["VIEW_CHANNEL"], &["caller("]),
    ),
    (
        "http/messages.rs",
        "get",
        "/api/v1/channels/{channel_id}/messages/{message_id}/reaction-summaries",
        perms_and(&["VIEW_CHANNEL"], &["caller("]),
    ),
    (
        "http/pins.rs",
        "get",
        "/api/v1/channels/{channel_id}/pins",
        perms_and(&["VIEW_CHANNEL"], &["caller("]),
    ),
    (
        "http/messages.rs",
        "post",
        "/api/v1/messages/{message_id}/thumbnail",
        perms_and(
            &["VIEW_CHANNEL"],
            &["caller(", "authorized_images(", "current_cards("],
        ),
    ),
    (
        "http/messages.rs",
        "get",
        "/api/v1/messages/{message_id}/card/pictures/{index}",
        perms_and(&["VIEW_CHANNEL"], &["caller(", "authorized_picture("]),
    ),
    (
        "http/gifs.rs",
        "post",
        "/api/v1/gifs/search",
        scoped(
            &["authorize(", "caller("],
            "registered human members can search the enabled GIF catalog",
        ),
    ),
    (
        "http/gifs.rs",
        "get",
        "/api/v1/gifs/{variant}/{id}",
        scoped(
            &["authorize(", "caller(", "valid_id("],
            "registered human members can fetch catalog items by provider ID",
        ),
    ),
    (
        "http/attachments.rs",
        "post",
        "/api/v1/me/photo",
        scoped(
            &["caller(", "normalize_photo(", "mark_photo("],
            "creates a sanitized photo for the caller only",
        ),
    ),
    (
        "http/attachments.rs",
        "get",
        "/api/v1/me/photo",
        scoped(
            &["caller(", "photo_revision("],
            "only the current member's photo revision",
        ),
    ),
    (
        "http/attachments.rs",
        "post",
        "/api/v1/attachments",
        perms_and(&["VIEW_CHANNEL", "ATTACH_FILES"], &["caller("]),
    ),
    (
        "http/attachments.rs",
        "get",
        "/api/v1/attachments/{attachment_id}/{filename}",
        perms_and(
            &["VIEW_CHANNEL"],
            &["authorize(", "caller(", "may_read(", "refuse_emoji("],
        ),
    ),
    (
        "http/emoji.rs",
        "post",
        "/api/v1/emoji",
        perms_and(
            &["CREATE_EMOJI", "MANAGE_EMOJI"],
            &["caller(", "admit(", "available(", "reserve("],
        ),
    ),
    (
        "http/emoji.rs",
        "get",
        "/api/v1/emoji/images/{attachment_id}",
        scoped(
            &["caller(", "by_attachment("],
            "any signed-in member or bot; only images of the current emoji set, no signed links",
        ),
    ),
    (
        "http/audit.rs",
        "get",
        "/api/v1/audit-log",
        perms_and(&["VIEW_AUDIT_LOG"], &["caller("]),
    ),
    (
        "http/invites.rs",
        "get",
        "/api/v1/invites",
        perms_and(
            &["MANAGE_SERVER", "CREATE_INVITES"],
            &["caller(", "(!manager).then_some(user)"],
        ),
    ),
    (
        "http/role_admin.rs",
        "post",
        "/api/v1/members/{member_id}/role-access",
        perms_and(
            &["MANAGE_ROLES", "MANAGE_CHANNELS"],
            &["caller(", "db::users::get(", "preview_roles("],
        ),
    ),
    (
        "http/role_admin.rs",
        "get",
        "/api/v1/channels/{channel_id}/room-access",
        scoped(
            &["caller(", "can_manage_room(", "invite_only("],
            "only the private room manager can read admissions",
        ),
    ),
    (
        "http/role_admin.rs",
        "get",
        "/api/v1/channels/{channel_id}/admins",
        perms_and(&["MANAGE_CHANNELS"], &["caller(", "can_manage_room("]),
    ),
    (
        "http/role_admin.rs",
        "get",
        "/api/v1/channels/{channel_id}/overrides",
        perms_and(&["MANAGE_CHANNELS", "VIEW_CHANNEL"], &["caller("]),
    ),
    (
        "http/webhook_admin.rs",
        "get",
        "/api/v1/webhooks",
        perms_and(&["MANAGE_SERVER"], &["caller("]),
    ),
    (
        "http/webhooks.rs",
        "post",
        "/api/v1/webhooks/{webhook_id}/{token}",
        scoped(
            &["webhooks.execute("],
            "no bearer; Webhooks::execute compares the token hash before posting",
        ),
    ),
    (
        "http/webhooks.rs",
        "post",
        "/api/v1/webhooks/{webhook_id}/preview",
        scoped(&["caller(", "webhooks.preview("], WEBHOOK_MANAGER),
    ),
    (
        "http/webhooks.rs",
        "post",
        "/api/v1/webhooks/{webhook_id}/preview/pictures/{index}",
        scoped(&["caller(", ".preview_picture("], WEBHOOK_MANAGER),
    ),
    (
        "http/webhooks.rs",
        "post",
        "/api/v1/webhooks/{webhook_id}/test",
        scoped(&["caller(", "webhooks.test("], WEBHOOK_MANAGER),
    ),
    (
        "http/webhooks.rs",
        "post",
        "/api/v1/webhooks/{webhook_id}/groups/{group_id}/post",
        scoped(&["caller(", ".post_now("], WEBHOOK_MANAGER),
    ),
    (
        "http/bots.rs",
        "post",
        "/api/v1/channels/{channel_id}/messages",
        BOT_ACTION,
    ),
    (
        "http/bots.rs",
        "patch",
        "/api/v1/messages/{message_id}",
        BOT_ACTION,
    ),
    (
        "http/bots.rs",
        "delete",
        "/api/v1/messages/{message_id}",
        BOT_ACTION,
    ),
    ("http/bots.rs", "post", "/api/v1/dms", BOT_ACTION),
    ("http/bots.rs", "get", "/api/v1/emoji", BOT_ACTION),
    (
        "http/bots.rs",
        "delete",
        "/api/v1/emoji/{emoji_id}",
        BOT_ACTION,
    ),
    (
        "http/bots.rs",
        "put",
        "/api/v1/messages/{message_id}/reactions/{emoji}",
        BOT_ACTION,
    ),
    (
        "http/bots.rs",
        "delete",
        "/api/v1/messages/{message_id}/reactions/{emoji}",
        BOT_ACTION,
    ),
    (
        "http/bots.rs",
        "get",
        "/api/v1/messages/{message_id}/reactions/{emoji}",
        BOT_ACTION,
    ),
    (
        "http/bots.rs",
        "get",
        "/api/v1/members",
        scoped(
            &["caller(", "spend_bot("],
            "every signed-in account gets the whole member list in its Welcome",
        ),
    ),
    (
        "http/bots.rs",
        "get",
        "/api/v1/channels",
        scoped(
            &["caller(", "channel_view(", "direct_page("],
            "guild channels the bot can view after its scope cap, and its own DMs",
        ),
    ),
    (
        "http/bots.rs",
        "get",
        "/api/v1/events",
        scoped(
            &["caller(", "bot_events("],
            "bot token; the stream applies a QUIC session's filters (connection/bots.rs)",
        ),
    ),
    (
        "http/info.rs",
        "get",
        "/api/v1/server",
        open("public server description and certificate fingerprint"),
    ),
    (
        "http/join.rs",
        "get",
        "/join",
        scoped(
            &["uri.query().is_some()", "header::CONTENT_SECURITY_POLICY"],
            "public invitation handoff rejects query strings and serves a fixed page with a restrictive policy",
        ),
    ),
    (
        "tls.rs",
        "get",
        "/.well-known/acme-challenge/{token}",
        open("ACME HTTP-01 key authorization; public by protocol design"),
    ),
    (
        "http/internal.rs",
        "get",
        "/healthz",
        open("internal operator listener only; loopback by default"),
    ),
    (
        "http/internal.rs",
        "get",
        "/metrics",
        open("internal operator listener only; loopback by default"),
    ),
    (
        "http/internal.rs",
        "get",
        "/connections",
        open("redacted diagnostics on the internal operator listener; loopback by default"),
    ),
];

/// Files that contain `Msg::X(..) =>` arms but are not authenticated
/// handlers. The spike accepts any username by design and binds loopback.
const NOT_HANDLERS: &[(&str, &str)] = &[
    ("lib.rs", "unauthenticated voice spike, loopback only"),
    (
        "connection.rs",
        "transport dispatcher for Hello, Ping, ListWelcomePage and GetConnectionStats",
    ),
];

/// Calls that perform a permission check.
const CHECK_CALLS: &[&str] = &[".check(", ".require(", ".allow(", ".holds("];

/// Paths that are not commands but must keep a visibility or revocation
/// check: `(file, function, calls it must reach)`. These close the gaps T-090
/// found, where a command was authorized but its output or its leftovers
/// were not.
const OUTBOUND: &[(&str, &str, &[&str])] = &[
    // What an app keeps: one rule decides who sees others' entries, and each
    // update asks again whether the member may still use the app.
    ("apps/watch.rs", "tell", &["may_use(", "updates("]),
    ("apps/watch.rs", "view", &["sees_others("]),
    ("apps/change.rs", "visible", &["sees_others("]),
    ("apps/change.rs", "pointers", &["visible("]),
    // One authority check protects commands, timeout notices and reasons.
    (
        "perms.rs",
        "can_time_out",
        &[
            "Permissions::TIMEOUT_MEMBERS",
            "actor != target",
            "is_administrator(target)",
            "hierarchy_allows(",
        ],
    ),
    (
        "snapshot.rs",
        "delivers",
        &["MemberTimeoutChanged", "can_time_out("],
    ),
    ("http/audit.rs", "entry_json", &["can_time_out("]),
    // Every member route's `caller(` is this one check.
    (
        "http/member.rs",
        "caller",
        &["bearer(", "authenticate_bearer("],
    ),
    // The preview must only list channels visible to the requesting manager.
    (
        "perms.rs",
        "preview_roles",
        &[
            "server_permissions(actor)",
            "Permissions::MANAGE_ROLES",
            "Permissions::MANAGE_CHANNELS",
            "channel_permissions(actor,",
            "Permissions::VIEW_CHANNEL",
        ],
    ),
    // Profile and Welcome share a bearer check and manager guard across modules.
    (
        "http/server_settings.rs",
        "manager",
        &[
            "caller(",
            "require_manager(",
            ".is_bot(",
            ".check(",
            "Permissions::MANAGE_SERVER",
        ],
    ),
    // The actor's own reply passes the fan-out filter and the voice-state gate.
    (
        "connection.rs",
        "reply_visible",
        &["snapshot::delivers(", "admit_voice("],
    ),
    // Bus events, and the people sent along with a voice room, pass the
    // filter and the gate: the registry's, or that of a bot's stream.
    (
        "connection.rs",
        "admitted",
        &["snapshot::delivers(", "admit_voice(", "seen.admit("],
    ),
    ("connection.rs", "on_message", &["= admitted("]),
    ("connection.rs", "show_people", &["= admitted("]),
    // The peer cannot select a different connection for its loss counters.
    (
        "connection.rs",
        "handle",
        &["sending_path(context.conn_id)"],
    ),
    // Only an active member can continue a negotiated sign-in. Voice::fill
    // filters the page, then the writer checks queued tracks again.
    ("connection.rs", "read_inbound", &["pager.reply("]),
    (
        "connection/paging.rs",
        "reply",
        &[
            "self.accepts(",
            "session_alive(",
            "load_person(",
            "voice.fill(",
        ],
    ),
    ("connection.rs", "run", &["filter_queued_tracks("]),
    (
        "connection/paging.rs",
        "filter_queued_tracks",
        &[".holds(", "Permissions::VIEW_CHANNEL"],
    ),
    // A bot's event stream passes the same filter and the voice-state gate.
    ("connection/bots.rs", "forward", &["super::admitted("]),
    // A bot is capped by the scopes of the token it signed in with.
    ("connection/bots.rs", "bot_caller", &["bot_token("]),
    // A stream never opens on a revoked token: refused if this process
    // revoked it, rechecked in the database after its slot is taken.
    ("handlers/bots.rs", "open_stream", &["dead.contains("]),
    ("connection/bots.rs", "bot_events", &["still_signed_in("]),
    // A kick or ban ends a bot's streams with its connections.
    (
        "handlers/moderation.rs",
        "disconnect",
        &["disconnect_user(", "end_streams_of("],
    ),
    ("handlers/moderation.rs", "kick", &["self.disconnect("]),
    ("handlers/moderation.rs", "ban", &["self.disconnect("]),
    // A leave names no channel; only connections that saw the arrival get it.
    ("registry.rs", "enqueue", &["admit("]),
    // Seats are rechecked after every role, grant, override or guild channel
    // change, after every Hello's permission reload, and on resume.
    (
        "voice/session.rs",
        "refresh_seats",
        &["may_hold(", ".refresh("],
    ),
    (
        "connection.rs",
        "replies",
        &["refreshes_guild", "refresh_seats("],
    ),
    ("connection.rs", "prepare_welcome", &["refresh_seats("]),
    ("voice/session.rs", "resume", &["may_hold("]),
    (
        "voice/session.rs",
        "may_hold",
        &["Permissions::VIEW_CHANNEL", "Permissions::CONNECT"],
    ),
    // A moderator cannot move into or out of a channel they cannot see.
    (
        "voice/session.rs",
        "move_member",
        &[
            "self.sees(actor, channel_id)",
            "self.sees(actor, seat.channel)",
        ],
    ),
    // The CLI ban revokes invites like the command does.
    (
        "handlers/moderation.rs",
        "ban_account",
        &["revoke_by_creator("],
    ),
];

#[test]
fn every_client_command_is_classified() {
    let proto = fs::read_to_string(proto_dir().join("envelope.proto")).unwrap();
    let variants = client_variants(&proto);
    assert!(variants.len() > 30, "parsed {variants:?}");
    let listed: BTreeSet<&str> = COMMANDS.iter().map(|(name, _)| *name).collect();
    let missing: Vec<_> = variants.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&variants).collect();
    assert!(
        missing.is_empty(),
        "ClientEnvelope commands without an authorization policy in \
         tests/authorization_audit.rs: {missing:?}"
    );
    assert!(
        stale.is_empty(),
        "policies for commands that no longer exist: {stale:?}"
    );
    for (name, command) in COMMANDS {
        match command {
            Command::Transport(reason) => assert!(!reason.is_empty(), "{name}"),
            Command::Handled(handlers) => {
                for (file, policy) in *handlers {
                    assert!(
                        !policy.perms.is_empty() || !policy.reason.is_empty(),
                        "{name} in {file}: a policy without permission bits needs a reason"
                    );
                }
            }
        }
    }
}

#[test]
fn every_dispatch_arm_reaches_its_checks() {
    let sources = Sources::load();
    let arms = sources.dispatch_arms();
    let mut failures = Vec::new();
    let mut seen = BTreeSet::new();
    for arm in &arms {
        seen.insert((arm.command.clone(), arm.file.clone()));
        let Some((_, command)) = COMMANDS.iter().find(|(name, _)| *name == arm.command) else {
            failures.push(format!(
                "{}: `Msg::{}` is dispatched but has no policy",
                arm.file, arm.command
            ));
            continue;
        };
        let policy = match command {
            Command::Handled(handlers) => handlers
                .iter()
                .find(|(file, _)| *file == arm.file)
                .map(|(_, policy)| *policy),
            Command::Transport(_) => None,
        };
        let Some(policy) = policy else {
            failures.push(format!(
                "{}: `Msg::{}` is dispatched to `{}` but the audit does not list this file \
                 for it; classify it in COMMANDS",
                arm.file, arm.command, arm.handler
            ));
            continue;
        };
        let reached = sources.reachable(&arm.file, &arm.handler);
        failures.extend(policy_failures(
            &format!("{}: `Msg::{}` -> `{}`", arm.file, arm.command, arm.handler),
            policy,
            &reached,
        ));
    }
    for (name, command) in COMMANDS {
        if let Command::Handled(handlers) = command {
            for (file, _) in *handlers {
                if !seen.contains(&((*name).to_owned(), (*file).to_owned())) {
                    failures.push(format!(
                        "{file}: expected a dispatch arm for `Msg::{name}`; the audit is stale"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "authorization audit failed:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn every_http_route_reaches_its_checks() {
    let sources = Sources::load();
    let routes = sources.routes();
    let mut failures = Vec::new();
    for route in &routes {
        let Some((_, _, _, policy)) = ROUTES.iter().find(|(file, method, path, _)| {
            *file == route.file && *method == route.method && *path == route.path
        }) else {
            failures.push(format!(
                "{}: `{} {}` -> `{}` has no policy in ROUTES",
                route.file,
                route.method.to_uppercase(),
                route.path,
                route.handler
            ));
            continue;
        };
        let reached = sources.reachable(&route.file, &route.handler);
        failures.extend(policy_failures(
            &format!(
                "{}: `{} {}` -> `{}`",
                route.file,
                route.method.to_uppercase(),
                route.path,
                route.handler
            ),
            *policy,
            &reached,
        ));
    }
    for (file, method, path, _) in ROUTES {
        if !routes
            .iter()
            .any(|route| route.file == *file && route.method == *method && route.path == *path)
        {
            failures.push(format!(
                "{file}: expected route `{method} {path}`; the audit is stale"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "authorization audit failed:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn visibility_follows_every_outbound_path() {
    let sources = Sources::load();
    let mut failures = Vec::new();
    for (file, function, calls) in OUTBOUND {
        let reached = sources.reachable(file, function);
        if reached.is_empty() {
            failures.push(format!("{file}: `{function}` is gone; the audit is stale"));
            continue;
        }
        for call in *calls {
            if !reached.contains(call) {
                failures.push(format!("{file}: `{function}` never reaches `{call}`"));
            }
        }
    }
    // The audit-log query is a string literal, so read the raw source.
    let audit = sources
        .raw
        .get("db/audit_log.rs")
        .cloned()
        .unwrap_or_default();
    if !audit.contains("action NOT LIKE 'dm.%'") {
        failures.push("db/audit_log.rs: the audit page no longer hides dm.* rows".to_owned());
    }
    assert!(
        failures.is_empty(),
        "authorization audit failed:\n  {}",
        failures.join("\n  ")
    );
}

/// The route policies look for `caller(`, so no route file may have a sign-in
/// check of its own behind that name. The bot API's `caller` takes bot tokens
/// only. The emoji routes take both; theirs hands member sessions to the
/// shared one.
#[test]
fn member_routes_share_one_sign_in_check() {
    let sources = Sources::load();
    let http = || {
        sources
            .stripped
            .iter()
            .filter(|(file, _)| file.starts_with("http/"))
    };
    let checking: Vec<_> = http()
        .filter(|(_, source)| source.text.contains("authenticate_bearer("))
        .map(|(file, _)| file.as_str())
        .collect();
    assert_eq!(checking, ["http/member.rs"]);
    let named: Vec<_> = http()
        .filter(|(_, source)| source.text.contains("fn caller("))
        .map(|(file, _)| file.as_str())
        .collect();
    assert_eq!(named, ["http/bots.rs", "http/emoji.rs", "http/member.rs"]);
    assert!(
        sources
            .reachable("http/emoji.rs", "caller")
            .contains("member::caller(")
    );
}

#[test]
fn no_file_hides_commands_behind_an_alias() {
    let sources = Sources::load();
    let hidden: Vec<_> = sources
        .stripped
        .iter()
        .filter(|(_, source)| source.text.contains("client_envelope::Msg as"))
        .map(|(file, _)| file.clone())
        .collect();
    assert!(
        hidden.is_empty(),
        "the audit looks for `Msg::`; these files alias the command enum: {hidden:?}"
    );
}

#[test]
fn the_scanner_follows_or_patterns() {
    let text = strip(
        "match msg { Msg::A(_) | Msg::B(_) => Some(self.handle(msg)), \
         Msg::C(c) => c.id, _ => None }",
    );
    let arms: Vec<_> = arms_in("demo.rs", &text)
        .iter()
        .map(|arm| format!("{}->{}", arm.command, arm.handler))
        .collect();
    assert_eq!(arms, ["A->handle", "B->handle"]);
    assert!(or_pattern_call("| Msg::B(_)) { return; } => self.x(").is_none());
}

#[test]
fn webhook_settings_routes_check_the_manager() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/handlers/webhooks.rs");
    let file = SourceFile::new(&fs::read_to_string(path).expect("handler source"));
    for method in ["preview", "preview_picture", "test", "post_now"] {
        let policy = perms_and(&["MANAGE_SERVER"], &["managed_webhook("]);
        let failures = policy_failures(method, policy, &file.reachable(method));
        assert_eq!(failures, Vec::<String>::new());
    }
}

#[test]
fn route_policy_uses_the_function_body_after_destructured_parameters() {
    let policy = perms_and(&["VIEW_CHANNEL"], &["caller(", "authorized_image("]);
    for query in ["Query(query)", "Query(ThumbnailQuery { slot })"] {
        let source = format!(
            "async fn thumbnail({query}: Query<ThumbnailQuery>, bytes: [u8; 8]) {{
                 caller();
                 authorized_image();
             }}
             fn authorized_image() {{ perms.check(actor, None, Permissions::VIEW_CHANNEL); }}"
        );
        let file = SourceFile::new(&source);
        let failures = policy_failures("thumbnail", policy, &file.reachable("thumbnail"));
        assert!(failures.is_empty(), "{query}: {failures:?}");

        // Leave a real check in the next function. It must not count after
        // removing the call that connects it to the handler.
        let missing = SourceFile::new(&source.replace("authorized_image();", ""));
        let failures = policy_failures("thumbnail", policy, &missing.reachable("thumbnail"));
        assert!(
            failures
                .iter()
                .any(|f| f.contains("never calls a permission check"))
        );
        assert!(
            failures
                .iter()
                .any(|f| f.contains("never reaches `authorized_image("))
        );
    }
}

#[test]
fn the_scanner_sees_through_helpers_and_ignores_strings() {
    let source = r##"
        fn handler(&self) {
            tracing::info!("Permissions::KICK_MEMBERS in a string does not count");
            // Permissions::BAN_MEMBERS in a comment does not count
            let _ = r#"{"Permissions::MUTE_MEMBERS"}"#;
            let _ = '{';
            self.require(actor, Permissions::MANAGE_ROLES)?;
            helper();
        }
        fn helper() { guard_call(); }
        fn require(&self) { self.perms.check(actor, None, permission) }
    "##;
    let file = SourceFile::new(source);
    let reached = file.reachable("handler");
    assert!(reached.contains("Permissions::MANAGE_ROLES"));
    assert!(reached.contains("guard_call("));
    assert!(reached.contains(".check("));
    for hidden in ["KICK_MEMBERS", "BAN_MEMBERS", "MUTE_MEMBERS"] {
        assert!(!reached.contains(hidden), "{hidden} leaked from a literal");
    }
    let failures = policy_failures("demo", perms(&["KICK_MEMBERS"]), &reached);
    assert_eq!(failures.len(), 1, "{failures:?}");
}

fn policy_failures(label: &str, policy: Policy, reached: &str) -> Vec<String> {
    let mut failures = Vec::new();
    for bit in policy.perms {
        if !reached.contains(&format!("Permissions::{bit}")) {
            failures.push(format!("{label} never names Permissions::{bit}"));
        }
    }
    if !policy.perms.is_empty() && !CHECK_CALLS.iter().any(|call| reached.contains(call)) {
        failures.push(format!("{label} never calls a permission check"));
    }
    for guard in policy.guards {
        if !reached.contains(guard) {
            failures.push(format!("{label} never reaches `{guard}`"));
        }
    }
    failures
}

fn proto_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ss-proto/proto/sideband/v1")
}

/// Message names inside `oneof msg { ... }` of `message ClientEnvelope`.
fn client_variants(proto: &str) -> BTreeSet<&str> {
    let start = proto
        .find("message ClientEnvelope")
        .expect("ClientEnvelope");
    let body = &proto[start..];
    let oneof = body.find("oneof msg").expect("oneof msg");
    let body = &body[oneof..];
    let open = body.find('{').expect("oneof body");
    let close = body.find('}').expect("oneof end");
    body[open + 1..close]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .filter_map(|line| line.split_whitespace().next())
        .collect()
}

struct Arm {
    file: String,
    command: String,
    handler: String,
}

struct Route {
    file: String,
    method: String,
    path: String,
    handler: String,
}

/// Every `.rs` file under `src/`, keyed by its path relative to `src/`.
struct Sources {
    raw: BTreeMap<String, String>,
    stripped: BTreeMap<String, SourceFile>,
}

impl Sources {
    fn load() -> &'static Self {
        static SOURCES: std::sync::OnceLock<Sources> = std::sync::OnceLock::new();
        SOURCES.get_or_init(Self::read)
    }

    fn read() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut raw = BTreeMap::new();
        walk(&root, &root, &mut raw);
        let stripped = raw
            .iter()
            .map(|(name, text)| (name.clone(), SourceFile::new(text)))
            .collect();
        Self { raw, stripped }
    }

    fn reachable(&self, file: &str, function: &str) -> String {
        self.stripped
            .get(file)
            .map(|source| source.reachable(function))
            .unwrap_or_default()
    }

    /// `Msg::Name(..) => ... self.method(` arms outside [`NOT_HANDLERS`].
    fn dispatch_arms(&self) -> Vec<Arm> {
        self.stripped
            .iter()
            .filter(|(file, _)| !NOT_HANDLERS.iter().any(|(name, _)| name == *file))
            .flat_map(|(file, source)| arms_in(file, &source.text))
            .collect()
    }

    /// `.route("path", method(handler))` calls. Read from the raw text
    /// because the path is a string literal.
    fn routes(&self) -> Vec<Route> {
        let mut routes = Vec::new();
        for (file, text) in &self.raw {
            let compact: String = text.split_whitespace().collect();
            let mut from = 0;
            while let Some(found) = compact[from..].find(".route(\"") {
                let start = from + found + ".route(\"".len();
                from = start;
                let Some(path_end) = compact[start..].find('"') else {
                    continue;
                };
                let path = &compact[start..start + path_end];
                let rest = compact[start + path_end + 1..]
                    .strip_prefix(',')
                    .unwrap_or_default();
                let method: String = rest.chars().take_while(char::is_ascii_lowercase).collect();
                let Some(handler) = rest[method.len()..].strip_prefix('(') else {
                    continue;
                };
                let handler: String = handler
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect();
                routes.push(Route {
                    file: file.clone(),
                    method,
                    path: path.to_owned(),
                    handler,
                });
            }
        }
        routes
    }
}

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(root, &path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(name, fs::read_to_string(&path).unwrap());
        }
    }
}

/// `Msg::Name(..) => ... self.method(` arms in one stripped file. An
/// or-pattern (`Msg::A(..) | Msg::B(..) => ...`) yields one arm per
/// alternative, all with the arm's handler.
fn arms_in(file: &str, text: &str) -> Vec<Arm> {
    let mut arms = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("Msg::") {
        let at = from + found;
        from = at + 5;
        if text[..at].ends_with("server_envelope::") {
            continue;
        }
        let name: String = text[at + 5..]
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        let after = &text[at + 5 + name.len()..];
        if !after.starts_with('(') {
            continue;
        }
        let Some(close) = after.find(')') else {
            continue;
        };
        let rest = after[close + 1..].trim_start();
        let handler = if rest.starts_with("=>") || rest.starts_with('|') {
            // `Msg::X(command) => Some(self.handler(..))`, possibly after
            // further `| Msg::Y(..)` alternatives.
            or_pattern_call(rest)
        } else if rest.starts_with('=') {
            // `let Msg::X(command) = msg else { return None };
            //  Some(self.handler(..))`
            let_else_call(rest)
        } else {
            None
        };
        let Some(handler) = handler else {
            continue;
        };
        arms.push(Arm {
            file: file.to_owned(),
            command: name,
            handler,
        });
    }
    arms
}

/// The handler of a match arm, starting at its `=>` or at the `|` after one
/// alternative of an or-pattern. Only further `Msg::Name(..)` alternatives may
/// precede the `=>`; anything else is not a dispatch arm.
fn or_pattern_call(rest: &str) -> Option<String> {
    let mut text = rest;
    loop {
        text = text.trim_start();
        if let Some(arm) = text.strip_prefix("=>") {
            let end = arm
                .find("Msg::")
                .into_iter()
                .chain(arm.find("_ =>"))
                .min()
                .unwrap_or(arm.len());
            return first_self_call(&arm[..end]);
        }
        text = text.strip_prefix('|')?.trim_start().strip_prefix("Msg::")?;
        let name_len = text
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .count();
        text = text[name_len..].strip_prefix('(')?;
        text = &text[text.find(')')? + 1..];
    }
}

/// The first `self.method(` after a `let ... else { ... }` block, before the
/// enclosing function ends.
fn let_else_call(rest: &str) -> Option<String> {
    let statement_end = rest.find(';')?;
    let else_at = rest[..statement_end].find("else")?;
    let block = body_after(&rest[else_at..])?;
    let after = &rest[else_at + rest[else_at..].find(block)? + block.len()..];
    let end = after.find("fn ").unwrap_or(after.len());
    first_self_call(&after[..end])
}

fn first_self_call(text: &str) -> Option<String> {
    let at = text.find("self.")?;
    let name: String = text[at + 5..]
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect();
    text[at + 5 + name.len()..].starts_with('(').then_some(name)
}

/// One file with strings and comments blanked, plus its function bodies.
struct SourceFile {
    text: String,
    functions: BTreeMap<String, String>,
}

// A signature may itself contain blocks or semicolons. Take the parser's
// body span from the original source before stripping literals and comments.
struct Bodies<'a> {
    source: &'a str,
    functions: BTreeMap<String, String>,
}

impl Bodies<'_> {
    fn record(&mut self, name: &syn::Ident, block: &syn::Block) {
        let range = block.brace_token.span.join().byte_range();
        self.functions
            .entry(name.to_string())
            .or_default()
            .push_str(&strip(&self.source[range]));
    }
}

impl Visit<'_> for Bodies<'_> {
    fn visit_item_fn(&mut self, item: &syn::ItemFn) {
        self.record(&item.sig.ident, &item.block);
        syn::visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &syn::ImplItemFn) {
        self.record(&item.sig.ident, &item.block);
        syn::visit::visit_impl_item_fn(self, item);
    }

    fn visit_trait_item_fn(&mut self, item: &syn::TraitItemFn) {
        if let Some(body) = &item.default {
            self.record(&item.sig.ident, body);
        }
        syn::visit::visit_trait_item_fn(self, item);
    }
}

impl SourceFile {
    fn new(source: &str) -> Self {
        let mut bodies = Bodies {
            source,
            functions: BTreeMap::new(),
        };
        bodies.visit_file(
            &syn::parse_file(source).expect("parse server source for authorization audit"),
        );
        Self {
            text: strip(source),
            functions: bodies.functions,
        }
    }

    /// The bodies of `function` and of every same-file function it calls.
    fn reachable(&self, function: &str) -> String {
        let mut seen = BTreeSet::new();
        let mut queue = vec![function.to_owned()];
        let mut out = String::new();
        while let Some(name) = queue.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let Some(body) = self.functions.get(&name) else {
                continue;
            };
            out.push_str(body);
            out.push('\n');
            for callee in self.functions.keys() {
                if !seen.contains(callee) && calls(body, callee) {
                    queue.push(callee.clone());
                }
            }
        }
        out
    }
}

/// Whether `body` calls `name(` as a function or method.
fn calls(body: &str, name: &str) -> bool {
    let pattern = format!("{name}(");
    body.match_indices(&pattern).any(|(at, _)| {
        !body[..at]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    })
}

/// The braced block after the `else` in a stripped let-else statement.
fn body_after(text: &str) -> Option<&str> {
    let open = text.find(['{', ';'])?;
    if text.as_bytes()[open] == b';' {
        return None;
    }
    let mut depth = 0_usize;
    for (index, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[open..=index]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Blanks string, raw-string, byte-string, and char literals and comments,
/// keeping everything else. Good enough for this crate's source.
fn strip(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = String::with_capacity(source.len());
    let mut index = 0;
    while index < bytes.len() {
        let rest = &source[index..];
        if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            index += end;
            continue;
        }
        if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |end| end + 2);
            index += end;
            continue;
        }
        let prefix_raw = rest.starts_with("r#") || rest.starts_with("r\"");
        let prefix_byte_raw = rest.starts_with("br#") || rest.starts_with("br\"");
        let starts_ident =
            index > 0 && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_');
        if (prefix_raw || prefix_byte_raw) && !starts_ident {
            let skip = usize::from(prefix_byte_raw) + 1;
            let hashes = rest[skip..].chars().take_while(|ch| *ch == '#').count();
            let quote = skip + hashes;
            if rest.as_bytes().get(quote) == Some(&b'"') {
                let terminator = format!("\"{}", "#".repeat(hashes));
                let end = rest[quote + 1..]
                    .find(&terminator)
                    .map_or(rest.len(), |end| quote + 1 + end + terminator.len());
                out.push_str("\"\"");
                index += end;
                continue;
            }
        }
        match bytes[index] {
            b'"' => {
                let mut end = index + 1;
                while end < bytes.len() && bytes[end] != b'"' {
                    end += if bytes[end] == b'\\' { 2 } else { 1 };
                }
                out.push_str("\"\"");
                index = end + 1;
            }
            b'\'' => {
                // A char literal closes within a few bytes; a lifetime does not.
                let close = rest[1..]
                    .char_indices()
                    .skip(1)
                    .take(10)
                    .find(|(_, ch)| *ch == '\'')
                    .map(|(at, _)| at + 1);
                let escaped = rest[1..].starts_with('\\');
                let single = rest[1..].chars().nth(1) == Some('\'');
                match close {
                    Some(close) if escaped || single => {
                        out.push_str("' '");
                        index += close + 1;
                    }
                    _ => {
                        out.push('\'');
                        index += 1;
                    }
                }
            }
            _ => {
                let ch = rest.chars().next().unwrap_or(' ');
                out.push(ch);
                index += ch.len_utf8();
            }
        }
    }
    out
}
