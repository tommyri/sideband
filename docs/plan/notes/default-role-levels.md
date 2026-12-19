# Default roles for a small server

[Admin, Mod and User #178](https://github.com/tommyri/sideband/issues/178) belongs in [server administration #162](https://github.com/tommyri/sideband/issues/162). The maintainer confirmed the permissions and the optional **Create Mod** flow for existing servers. The approved [FigCraft flows](../../design/replay/server-setup.md) are implemented in server administration.

## Confirmed defaults

| Level, highest first | Who gets it | Permissions on a new server |
| --- | --- | --- |
| Admin | The person who claims the owner invitation. Additional grants are explicit. | `ADMINISTRATOR` (1). Full server access, including private channels. |
| Mod | Nobody until assigned. An admin can edit, reorder or delete it. | Adds `KICK_MEMBERS`, `TIMEOUT_MEMBERS`, `MANAGE_MESSAGES`, `MUTE_MEMBERS` and `MOVE_MEMBERS` (8,389,040). |
| User | Everyone automatically, including Admin and Mod. | Existing `EVERYONE` (5,631,488). Read, post, upload, react, join voice, speak, share screens, invite, change own nickname and create emoji. |

Use [named permission flags](../../../crates/ss-core/src/permissions.rs) in code. The numbers above are regression checks. Mod adds only the five listed grants. It adds no ban, audit, channel, role or server management rights and cannot bypass private channel visibility. Additional roles and channel overrides can alter access.

Explain the limits before assignment. [Kick, timeout and mute](../../../crates/ss-server/src/perms.rs) apply to lower-ranked targets for a Mod. [Voice moves](../../../crates/ss-server/src/voice/session.rs) can also affect peers. A move bypasses Connect and the room capacity limit. The mover must see both rooms and the target must see the destination. [Delete messages](../../../crates/ss-server/src/handlers/messages.rs) can affect any author where the moderator has visibility and Manage messages. That grant also [bypasses slow mode](../../../crates/ss-server/src/handlers/moderation.rs). Pinning is a separate future requirement. The permissions comment mentions it but the current handler provides no pin action.

## Implementation sequence

1. **Seed new databases once.** In [Pool::open](../../../crates/ss-server/src/db/mod.rs), reuse the existing pre-migration freshness check. After migrations, use one [roles transaction](../../../crates/ss-server/src/db/roles.rs) to rename the default row to User at position 0, move Admin to 2 and insert Mod with a generated ID at 1. Keep `EVERYONE_ROLE_ID`, `is_default`, `ADMIN_ROLE_ID` and the [owner claim](../../../crates/ss-server/src/auth/mod.rs). Keep published migrations intact. Reopening a database, even an empty one, must never restore a deleted Mod or rewrite existing roles.
2. **Offer an explicit choice on existing servers.** Preview the same five grants before **Create Mod**. Cancel writes nothing. Confirm creates one unassigned role. Preserve existing names, positions, masks, assignments and overrides, including custom Mod and User roles. Check for a conflicting name and the role limit inside the [server write transaction](../../../crates/ss-server/src/handlers/roles.rs) to handle concurrent admins. Never match an existing role by name to change its grants.
3. **Keep the server authoritative.** Reuse `ensure_position`, `ensure_can_edit`, `ensure_grantable` and `set_user_roles`, including audit, permission reload and live updates. Use actual role IDs and the persisted default mask. Preserve the automatic baseline, its overrides and the literal `@everyone` mention with its separate permission. No extra User assignment or separate owner tier.
4. **Review and assign.** Extend the [role snapshot](../../../apps/desktop/src-tauri/src/role_admin.rs), [role list](../../../apps/desktop/src/features/admin/RoleManager.tsx) and [member assignments](../../../apps/desktop/src/features/admin/MemberRoles.tsx). Explain powers from current grants even after a rename or edit. Keep the default checked and locked. Preserve unrelated grants. Show combined access before and after saving, including overrides for channels visible to the inspecting admin. Resolve against current server data. Avoid disclosing hidden channel names. Reject stale changes and refresh the [member grouping](../../../apps/desktop/src-tauri/src/voice_view.rs) after assignment or removal.

## Implementation decisions

- [Create role → Moderator](../../../apps/desktop/src/features/admin/RoleEditor.tsx) remains the separate Kick-only template. Existing roles keep their grants.
- Optional **Create Mod** places the new role one rank above the automatic role. Older servers can have ties. Administrators remain protected regardless of position. The server checks the name case-insensitively and enforces capacity under its write lock.
- **Check access** uses the server’s permission resolver for proposed grants and current channel overrides. A hidden room is omitted when the manager cannot see it. A visible room with denied member access has a zero mask. The editor blocks saving when it observes a changed member assignment or a changed selected role.
- Automated checks cover fresh and reopened databases, private channel overrides, two-account HTTPS and QUIC checks, concurrent creation, permission hierarchy, role limits and Playwright assignment and removal at desktop and compact widths. The multi-machine [MR1–MR6](../../alpha-test-checklist.md#mac-and-windows--set-up-a-moderator-role) walkthrough remains manual.

## Verification

- Extend the [database open tests](../../../crates/ss-server/src/db/mod.rs) and [seed and grant tests](../../../crates/ss-server/src/db/roles.rs) for three fresh rows, stable IDs, exact masks, ordering and persistence after restart. Test a populated upgrade with custom Mod, User, renamed default, position gaps, grants and a private room override. Compare every existing row before and after opening. Repeat with an empty upgraded database.
- Check [client snapshots](../../../crates/ss-server/tests/client_core.rs), [role count limits](../../../crates/ss-server/tests/welcome_bound.rs) and [desktop controls](../../../apps/desktop/src/features/admin/roles.test.tsx). Exercise opt-in preview, cancellation, concurrent creation, exhausted capacity, missing rights, role edits during review and explicit assignment or removal with a second role preserved.
- Use separate owner, Mod, peer and ordinary member accounts. Verify ordinary joins receive only the baseline, unassigned Mod grants nothing, and the highest role determines member grouping. Check the five grants, peer movement, private channel denial and per-channel overrides. Attempt a ban, a self-promotion and an unauthorized Admin grant through server commands. Verify revocation takes effect while connected and survives reconnect.
- Compare desktop and compact flows with approved frames. Update [How roles work and the assignment walkthrough](../../user-guide.md#how-roles-work), [MR1–MR6](../../alpha-test-checklist.md#mac-and-windows--set-up-a-moderator-role) and the [data model](../03-data-model.md). Cover both fresh setup and an existing server.
