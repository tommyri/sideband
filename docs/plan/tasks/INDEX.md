# Task index

Status values: `todo` · `in-progress` · `awaiting-acceptance` · `done` ·
`blocked`. `in-progress` means code or automated work in the task's own scope
is still missing; `awaiting-acceptance` means it is merged and only hands-on
checks or a maintainer decision remain, each listed in the
**[acceptance matrix](ACCEPTANCE.md)**. Keep this table and the `Status:` line
in each task file in sync; after changing "Depends on" or adding a row, run
`just plan-index` (`just check` fails while the graph or waves are stale).
Sizes: S / M / L (see `00-overview.md`).

On 2026-11-11 T-099 moved every merged task whose only open items were
hands-on checks to `awaiting-acceptance` and collected those checks by
platform in [ACCEPTANCE.md](ACCEPTANCE.md). T-048 stayed `in-progress` for
code (the Windows hook fallback, or a waiver in T-106).

## Current work order

**18 December · Help during the first trial.** [Connection troubleshooting](T-208-connection-troubleshooting.md)
offers recovery in place and a short summary for the host.
[Report a problem](T-209-report-a-problem.md) opens from Help and Diagnostics,
including offline. The note stays out unless the author includes it.
Both approved designs are implemented. Next, run the [installed checks](../../alpha-test-checklist.md#connection-help-and-problem-reports)
on Windows x64 first. Repeat reporting on Apple silicon.

The desktop suite passed 786 frontend tests, 290 native tests and 126
Chromium checks. Two native tests were ignored. All 52 transport tests
passed. The 22 affected browser checks passed again after the final
focus, sizing and first-reading changes.

**18 December · Installation.** [Resume an invitation after installation](T-207-download-to-join.md)
and the website’s **W-009 · Return to your invitation** passed a local
two-site check with simulated downloads. Guests still ask their host for
the installer until a paired release and website origin are reviewed.
Run the [clean install trial](../../alpha-test-checklist.md#install-from-an-invitation)
on Windows x64 first and then on Apple silicon.

**Onboarding · 18 December.** [Simpler profile setup](T-205-first-profile.md)
and the [first headset check](T-206-first-voice.md) are implemented.
Guests choose both names on one screen and can check devices locally
from Welcome or Audio. Automated checks passed at both sizes.
Next, [try a first join](../../alpha-test-checklist.md#first-profile-and-username)
with an unaided guest and [check a USB headset](../../alpha-test-checklist.md#first-headset-check)
on Windows before a two-way call.

[Clickable invitations](T-203-invitation-links.md) and
[friendlier server verification](T-204-server-verification.md) landed in
`4b88676`. [Installed checks](ACCEPTANCE.md) start with a Windows guest.

**Screen sharing · 17 December.** [T-196](T-196-screen-share-audio.md)
adds Windows game audio in `6ab4730` after full-screen audio on Windows
and macOS in `99a1cb5`. Select the game itself to capture its process tree.
Run the [window](T-196-screen-share-audio.md#checking-windows-window-audio)
and [display](T-196-screen-share-audio.md#checking-display-audio)
isolation checks on a Windows gaming PC first. Then test with a game,
a voice call and a headset switch.
The Mac passed a local tone check with two external apps and a helper.
The Windows audio module passed a cross-target type check. Windows
runtime and installed two-computer checks remain open.
[T-197](T-197-share-quality.md) adds gaming presets, live quality changes
and individual viewer limits. A game and desktop comparison with two
viewers remains before acceptance.
[T-198](T-198-stream-playback.md) adds sound with independent volume
controls to the existing voice output. The approved picker and player
controls passed simulated desktop checks. Two listeners passed a
synthetic playback check. The approved single row is implemented at
both widths. LIVE opens details and Stop sound releases the audio
worker independently of video and voice.
[T-199](T-199-share-privacy.md) in `9c49f96` adds one-click privacy pause, source
switching and a configurable keyboard toggle. The two-viewer relay and
audio checks passed. Start [installed verification](T-199-share-privacy.md#installed-verification)
with a Windows game.
[T-200](T-200-multi-stream.md) in `556825f` prioritizes picture and sound when watching
several friends. The [approved controls](T-200-multi-stream.md#figcraft-review)
are implemented. [Three synthetic shares](T-200-multi-stream.md#delivery-baseline)
kept the focused picture at full quality and cut hidden video to zero.
The [installed check](T-200-multi-stream.md#installed-verification)
starts with a Windows game, voice and a second viewer.
See [Phase 5](#phase-5--screen-share) for ownership and order.

**Arrival and startup are implemented.** [T-192](T-192-invitation-first.md#verification)
and [T-193](T-193-preferred-server.md#verification) passed a packaged macOS
loopback check. Both focus Welcome without opening a channel or joining voice.
Next, run the [installed checks](ACCEPTANCE.md#desktop-app) on the remaining
devices and the [first-time guest trial](../notes/invitation-trial.md#how-to-run-the-comparison).
Keep the trial results separate from the scripted walkthroughs.

For new integration work, follow [Sideband Apps](../07-sideband-apps.md).
Start [T-166](T-166-app-author-guide.md) (author guide),
[T-167](T-167-webhook-recipes.md) (Komplett and Jellyfin) and
[T-169](T-169-app-installations.md) (ownership and grants)
in parallel. The [Phase 6 table](#phase-6--sideband-apps) tracks the
whole sequence. Existing installed acceptance and release gates stay open.

Follow [From invitation to a reliable call](../06-architecture-review.md).
T-131, T-132, T-133, T-135, T-137 and T-138 are done. Prioritize the
[T-134 installed checks](T-134-linux-profile-recovery.md) on Ubuntu and a
second OS. The [T-087 installed checks](T-058-global-app-shortcuts.md#manual-acceptance-matrix)
still require a listening peer. [T-139](T-139-welcome-size-coverage.md#measurements)
reproduced a sign-in refusal with a visible screen share.
[T-140](T-140-paged-welcome-server.md#measurements) verified that the same
viewer can sign in with paging. [T-141](T-141-paged-welcome-client.md#verification)
enabled Rust clients to merge pages with live events during sign-in and
recovery. [T-142](T-142-portable-profile-policy.md#verification) moved
membership and profile choices to client core. [T-143](T-143-onboarding-transitions.md#verification)
verified profile-first onboarding and recovery. [T-144](T-144-invitation-first-trial.md)
has two [playable routes](../notes/invitation-trial.md#figcraft-walkthroughs).
The maintainer chose invitation-first on 16 December. First-time guest
measurements remain open.
[T-145](T-145-moderator-move-state.md#verification) verified mute, deafen
and seat ownership across moderator moves. [T-146](T-146-live-history-pages.md#verification)
verified history loads during live activity. [T-149](T-149-voice-room-chat.md#verification)
added room chat without joining audio. [T-148](T-148-live-server-settings.md#verification)
added live updates and per-field settings review.
[T-151](T-151-watch-screen-shares.md#verification) added Watch and viewer
focus in Channels and Members. [T-150](T-150-chat-first-voice-rooms.md#verification)
added Welcome and independent room chat and voice actions.
[T-152](T-152-customize-server-welcome.md#verification) added a Welcome
editor with Markdown, personalized greetings, covers, announcements,
shortcuts, movable sections, accents, local event times and resources.
Admins can preview the page and review concurrent changes before publishing.
[T-153](T-153-display-settings.md#verification) added device preferences for
theme, size, clock and message spacing. [T-154](T-154-microphone-controls.md#verification)
added first-join push-to-talk setup, moved Open microphone users to Voice
activation and updated voice terminology.
[T-156](T-156-sound-design.md#verification) replaced the generated tones
with the approved Wood sounds. [T-155](T-155-notification-sounds.md#verification)
added ten device-wide switches and local previews to Notifications.
[T-055](T-055-notifications-sounds.md) retains the installed checks.
[T-157](T-157-share-picker.md#verification) added local thumbnails and
per-server sharing preferences. [T-158](T-158-embedded-viewer-decision.md)
records approval for an in-room player with optional pop-out.
[T-159](T-159-in-room-viewer.md) adds the approved in-room viewer, mini
player and explicit pop-out. [Installed playback and latency checks](ACCEPTANCE.md)
remain open across window systems.
[T-160](T-160-live-diagnostics.md#verification) added a separate Diagnostics
window with live screen sharing measurements and private reports.
[T-161](T-161-chat-media.md#verification) added media previews, a gallery
and cancellable downloads in conversations. Both were implemented in parallel.
[Installed checks](ACCEPTANCE.md) remain open for performance during calls,
playback and native file actions.
[T-162](T-162-upload-retention.md#verification) and
[T-163](T-163-upload-storage.md#verification) added **Server administration
→ Storage**. Expiry and manual cleanup preserve messages, revoke old links
and protect shared files. Managers can include private uploads in server-wide
date and size rules with anonymous totals. [Installed checks](ACCEPTANCE.md)
remain open for the upgrade prompt, native controls and changes seen by a
second client.
[T-164](T-164-inline-composer-emoji.md#verification) added inline server
emoji in drafts, replies and edits. [T-165](T-165-text-moderation.md#verification)
added member timeouts and slow mode in text channels and voice-room chat.
An unsent emoji reply stays editable throughout both waits.
[Installed checks](ACCEPTANCE.md) cover native input, screen readers and
moderation between two machines.
[T-147](T-147-installed-call-preparation.md) prepares the T-136 session
when multiple computers are available.
The [December tasks](#architecture-review-follow-ups)
extend the [testing-app milestone](../05-testing-app.md). T-018 and T-069
remain the owners of the listening verdict and VPS measurements.

## Earlier delivery notes

T-075 packaging, essential T-043 onboarding, T-044 voice UI, T-051 audio settings
and T-058 global shortcuts are implemented; platform acceptance remains open.
T-076 guided testing and evidence export are implemented. Next: collect real
cross-OS acceptance reports with the installed app; T-018 remains the release gate.
While hands-on testing is deferred, software development continues. The T-045
text-chat increments are implemented. T-045A adds usable live conversations; T-045B implements
rich text/composer completion with hardware performance acceptance still open.
T-045C implements attachments and previews; cross-platform media acceptance remains open.
T-063 live diagnostics and operator inspection are implemented; real-call and
dashboard deployment acceptance remain open.
T-056A adds invite administration, T-056B adds filtered audit history and T-056C adds
webhook management. T-056D adds channel management; T-056E adds roles, member assignments
and channel permission overrides. T-056F adds server settings; T-056G completes member moderation.
T-057 implements signed update packaging and manual-only release feeds; installed
upgrade/signing acceptance remains open.
T-018 gates voice-quality release approval, not UI development or test builds.
Implemented prerequisites may feed this milestone while their documented
manual acceptance remains in progress; do not mark those tasks done early.

Review of 2026-11-09: T-081 to T-101 below record defects and plan drift
found by a full read of the code. Do the voice-path tasks T-081 to T-085
before collecting listening or PTT acceptance evidence, since the defects
they fix would be scored as voice quality. T-018 now depends on T-081 to
T-084, and T-074 on the backend decision in T-100.

Historical work order from 2026-11-10, in waves of four.

1. T-082, T-081, T-085, T-090
2. T-083, T-086, T-091, T-093
3. T-084, T-097, then T-089 and T-095 in the free slots
4. T-088, T-092, T-094, T-098, T-101 (five at once: their files barely
   overlap; T-092 and T-098 share only `deploy/`)
5. T-099, T-096, T-102, T-103 (T-099 reconciles the plan with what waves
   1 to 4 decided)
6. T-104, T-105, T-107, T-109, T-110 (T-104 and T-105 needed T-096; the
   other three are T-099's follow-ups and touch none of their files)
7. T-108, T-111, T-112, T-113, T-064, with T-114 done by the maintainer's
   session (a one-file build script)
8. T-115, T-116, T-080 (T-116 and T-080 both touch the server's sign-in
   path; T-080 keeps its `connection.rs` edits to the `Hello` credential)
9. T-117, T-118, and the macOS half of T-100's LiveKit experiment (its
   prototype lives outside the workspace; Windows and Linux measurements
   need those machines)

Not agent work: T-106 (maintainer decisions).
T-067 needs a second reviewer and its 1 h fuzz runs need an otherwise idle
machine. T-011, T-012, T-018, T-019, T-069 and T-087 need Windows, Linux,
a VPS or hands-on listening.

T-100 kept the QUIC backend on 2026-11-16, which unblocks T-074.

## Phase 0 — Foundations

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-001](T-001-workspace-scaffolding.md) | Workspace scaffolding and CI | S | — | done |
| [T-002](T-002-protocol-schema.md) | Protocol schema v1 and `ss-proto` | M | T-001 | done |
| [T-003](T-003-core-types.md) | `ss-core`: ids, permissions, config, errors | S | T-001 | done |
| [T-004](T-004-quic-transport.md) | `ss-net`: QUIC, TLS/TOFU, control stream, datagram header | M | T-002, T-003 | done |

## Phase 1 — Voice spike

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-010](T-010-audio-device-layer.md) | `ss-audio` device layer | M | T-003 | done |
| [T-011](T-011-audio-windows-verification.md) | Windows audio verification | S | T-010 | todo |
| [T-012](T-012-audio-linux-verification.md) | Linux audio verification | S | T-010 | todo |
| [T-013](T-013-audio-macos-verification.md) | macOS audio verification | S | T-010 | done |
| [T-014](T-014-opus-codec.md) | Opus codec wrapper | S | T-003 | done |
| [T-015](T-015-jitter-buffer-mixer.md) | Jitter buffer, decoders, mixer | M | T-014 | done |
| [T-016](T-016-minimal-forwarding-server.md) | Minimal forwarding server | S | T-004 | done |
| [T-017](T-017-headless-cli-client.md) | Headless CLI client + latency measurement | M | T-010, T-014, T-015, T-016 | done |
| [T-018](T-018-spike-evaluation.md) | Voice-quality release gate vs TS3, parameter lock | S | T-017, T-081, T-082, T-083, T-084 | todo |
| [T-019](T-019-audio-macos-acceptance.md) | macOS audio manual acceptance, timestamp correction | S | T-013, T-054 | todo |

## Phase 2 — Server core

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-020](T-020-database-schema.md) | SQLite schema, migrations, repositories | M | T-003 | done |
| [T-021](T-021-auth-sessions-invites.md) | Auth, sessions, invites, owner bootstrap | M | T-020, T-004 | done |
| [T-022](T-022-permissions-engine.md) | Permissions engine and roles | M | T-020 | done |
| [T-023](T-023-channel-management.md) | Channel tree management + snapshot | M | T-021, T-022 | done |
| [T-024](T-024-presence-registry-fanout.md) | Connection registry, presence, event fan-out | M | T-021 | done |
| [T-025](T-025-voice-membership-media-router.md) | Voice membership and media router | M | T-016, T-022, T-024 | done |
| [T-026](T-026-text-messaging.md) | Text messaging | M | T-023, T-024 | done |
| [T-027](T-027-attachments.md) | Attachments | M | T-026 | done |
| [T-028](T-028-direct-messages.md) | DMs and group DMs | S | T-026 | done |
| [T-029](T-029-link-previews.md) | Link previews (SSRF-safe) | M | T-026 | done |
| [T-030](T-030-moderation.md) | Moderation + audit log | M | T-022, T-024, T-025 | done |
| [T-031](T-031-incoming-webhooks.md) | Incoming webhooks | S | T-026 | done |
| [T-032](T-032-server-config-ops.md) | Config, CLI, tracing, metrics, shutdown | S | T-021 | done |
| [T-033](T-033-tls-modes.md) | TLS modes (self-signed, files, ACME) | S | T-004, T-032 | done |
| [T-034](T-034-deployment.md) | Deployment artifacts | S | T-032 | done |

## Phase 3 — Desktop client

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-040](T-040-client-core-connection-state.md) | Client core: connection + state store | M | T-004, T-021, T-023, T-024, T-026 | done |
| [T-041](T-041-client-core-voice-session.md) | Client core: voice session | M | T-040, T-010, T-015, T-025 | done |
| [T-042](T-042-tauri-app-scaffold.md) | Tauri app scaffold and bridge | M | T-040 | done |
| [T-043](T-043-onboarding-ui.md) | Onboarding UI | M | T-042 | awaiting-acceptance |
| [T-044](T-044-channel-voice-ui.md) | Channel sidebar and voice UI | M | T-042, T-041 | awaiting-acceptance |
| [T-045](T-045-text-chat-ui.md) | Text chat UI (split into A–C) | L | T-042, T-027, T-029 | awaiting-acceptance |
| [T-045A](T-045A-live-text-chat.md) | Live text chat foundation | M | T-042, T-026 | done |
| [T-045B](T-045B-rich-chat-composer.md) | Rich text and composer completion | M | T-045A | awaiting-acceptance |
| [T-045C](T-045C-chat-attachments.md) | Chat attachments and previews | M | T-045A, T-027, T-029 | awaiting-acceptance |
| [T-046](T-046-dm-ui.md) | DM UI | S | T-045A, T-028 | done |
| [T-047](T-047-input-core.md) | `ss-input` core API and PTT state machine | S | T-003 | done |
| [T-048](T-048-input-windows.md) | `ss-input` Windows backend | S | T-047 | awaiting-acceptance |
| [T-049](T-049-input-macos.md) | `ss-input` macOS backend | S | T-047 | awaiting-acceptance |
| [T-050](T-050-input-linux.md) | `ss-input` Linux backends | M | T-047 | awaiting-acceptance |
| [T-051](T-051-audio-settings-ui.md) | Audio and voice settings UI | M | T-044, T-041, T-047 | awaiting-acceptance |
| [T-052](T-052-voice-activation.md) | Voice activation detection | S | T-010, T-014 | done |
| [T-053](T-053-audio-processing-chain.md) | Optional processing chain (AEC/NS/AGC) | M | T-010 | done |
| [T-054](T-054-macos-voiceio-mode.md) | macOS AUVoiceIO mode | M | T-013, T-053 | done |
| [T-055](T-055-notifications-sounds.md) | Notifications and sound cues | S | T-042, T-041 | awaiting-acceptance |
| [T-056](T-056-admin-ui.md) | Admin UI | M | T-042, T-030, T-023, T-031 | done |
| [T-056A](T-056A-invite-management.md) | Invite management UI and scoped history | S | T-042, T-030 | done |
| [T-056B](T-056B-audit-log.md) | Filterable audit-log viewer | S | T-042, T-030 | done |
| [T-056C](T-056C-webhook-management.md) | Webhook management UI and metadata history | S | T-042, T-031 | done |
| [T-056D](T-056D-channel-management.md) | Channel management UI | M | T-042, T-023 | done |
| [T-056E](T-056E-roles-permissions.md) | Roles, assignments and channel permissions UI | M | T-042, T-022, T-023 | done |
| [T-056F](T-056F-server-settings.md) | Server settings UI and persistent profile API | M | T-042, T-021, T-022, T-027 | done |
| [T-056G](T-056G-member-moderation.md) | Searchable members, timed bans and unban UI | M | T-042, T-030, T-056E | done |
| [T-057](T-057-packaging-updater.md) | Production packaging, signing, auto-update | M | T-042, T-075 | awaiting-acceptance |
| [T-058](T-058-global-app-shortcuts.md) | Global shortcuts wiring in the app | S | T-047, T-044, T-051 | awaiting-acceptance |
| [T-059](T-059-ml-noise-suppression.md) | ML noise suppression behind `deepfilter` | M | T-053 | blocked |
| [T-075](T-075-installable-test-builds.md) | Installable test builds and build identity — first priority | M | T-042 | awaiting-acceptance |
| [T-076](T-076-guided-voice-testing.md) | Guided voice tests and local evidence bundles | M | T-075, T-043, T-044, T-051, T-058 | awaiting-acceptance |

## Phase 4 — Hardening

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-060](T-060-reconnect-resilience.md) | Session resume, migration, restart handling | M | T-040, T-041, T-024, T-025 | done |
| [T-061](T-061-security-review-fuzzing.md) | Security review, fuzzing, rate limits | M | T-021, T-022, T-026, T-027, T-029, T-030, T-031 | done |
| [T-062](T-062-load-soak-test.md) | Load and soak testing | S | T-017, T-025, T-026 | done |
| [T-063](T-063-diagnostics.md) | Diagnostics panel and server dashboards | S | T-041, T-044, T-032, T-076 | awaiting-acceptance |
| [T-064](T-064-documentation.md) | Documentation | S | T-034, T-057 | awaiting-acceptance |
| [T-065](T-065-message-search.md) | Message search (FTS5) | S | T-026, T-045A, T-045B | done |
| [T-066](T-066-https-rest-listener.md) | Serve the public REST listener over TLS | M | T-033, T-061 | done |
| [T-067](T-067-security-acceptance.md) | Security acceptance: 1 h fuzz runs, doc review, licence policy | S | T-061 | todo |
| [T-068](T-068-server-hardening-followups.md) | Server hardening follow-ups (datagram cap, hashed invites, …) | M | T-061 | done |
| [T-069](T-069-vps-load-validation.md) | Load validation on the VPS, UDP buffer tuning | S | T-062, T-034 | todo |

## Phase 5 — Screen share

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-070](T-070-video-track-transport.md) | Server: video tracks, subscriptions, keyframe relay | M | T-025, T-004 | done |
| [T-071](T-071-screen-capture-encode.md) | Client: capture + hardware encode | L | T-070, T-041 | awaiting-acceptance |
| [T-072](T-072-stream-viewer.md) | Client: viewer (decode + wgpu window) | M | T-070, T-071 | awaiting-acceptance |
| [T-073](T-073-screen-share-ui.md) | Screen share UI | S | T-071, T-072, T-044 | awaiting-acceptance |
| [T-074](T-074-adaptive-bitrate.md) | Adaptive bitrate | L | T-070, T-071, T-072, T-100 | awaiting-acceptance |
| [T-196](T-196-screen-share-audio.md) | P0 · Capture sound by window or screen | L | T-070, T-071, T-074, T-157 | in-progress |
| [T-197](T-197-share-quality.md) | P0 · Gaming presets and live quality changes | M | T-074, T-157, T-159 | awaiting-acceptance |
| [T-198](T-198-stream-playback.md) | P1 · Share sound and mix it independently of voice | M | T-196, T-159 | in-progress |
| [T-199](T-199-share-privacy.md) | P1 · Pause privately and switch sources in place | M | T-196, T-157, T-159 | in-progress |
| [T-200](T-200-multi-stream.md) | P1 · Prioritize the focused share in a group | M | T-197, T-198, T-159 | in-progress |

The maintainer skipped [screen-share annotations (T-201)](T-201-share-annotations.md)
on 17 December 2026.

## Phase 6 — Sideband Apps

Use the [implementation plan](../07-sideband-apps.md) for priorities,
[issue mapping](../07-sideband-apps.md#github-issue-map) and shared checks.
The [architecture review](../notes/bot-platform-architecture.md) records
the baseline. T-080 shipped bot accounts and transports. GitHub #80 maps
to T-172. T-031 and T-056C already provide single-channel webhooks.

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-080](T-080-bot-api.md) | Bot accounts, HTTPS, SSE and native QUIC | M | T-021, T-022, T-026, T-064 | done |
| [T-166](T-166-app-author-guide.md) | P0 · One entry point for people and coding agents | M | T-031, T-080 | todo |
| [T-167](T-167-webhook-recipes.md) | P0 · Bring Komplett and Jellyfin to a test channel | S | T-031 | todo |
| [T-168](T-168-app-playground.md) | P0 · Preview a post and copy instructions for AI | M | T-056C, T-166, T-167 | todo |
| [T-169](T-169-app-installations.md) | P0 · App definitions, ownership and credential lifecycle | M | T-080, T-090 | todo |
| [T-170](T-170-app-access.md) | P0 · Enforce what each installation can see and do | M | T-169, T-165 | todo |
| [T-171](T-171-manage-apps.md) | P1 · Install, inspect and remove apps on desktop | M | T-168, T-170, T-148 | todo |
| [T-172](T-172-app-replay.md) | P1 · Resume permitted events after a disconnect | M | T-170 | todo |
| [T-173](T-173-app-cards.md) | P1 · Render bounded native cards in conversation history | M | T-168, T-146, T-161, T-162 | todo |
| [T-174](T-174-jellyfin-feed.md) | P1 · Group library additions into Jellyfin announcements | M | T-167, T-173 | todo |
| [T-175](T-175-app-subscriptions.md) | P1 · Follow a series or topic and choose a digest | M | T-174, T-155 | todo |
| [T-176](T-176-app-actions.md) | P1 · Declare, authorize and invoke named actions | M | T-170, T-141, T-166 | todo |
| [T-177](T-177-app-replies.md) | P1 · Deliver actions and accept public or private replies | M | T-172, T-176 | todo |
| [T-178](T-178-app-test-room.md) | P1 · Test an external app with synthetic events and failures | M | T-168, T-177 | todo |
| [T-179](T-179-app-controls.md) | P1 · Use slash commands, buttons, selects and forms | M | T-171, T-173, T-177 | todo |
| [T-180](T-180-app-activities.md) | P1 · Keep one shared activity with private views | M | T-173, T-177, T-137 | todo |
| [T-181](T-181-krillion-board.md) | P2 · Submit and correct a daily Krillion result | M | T-179, T-180 | todo |
| [T-182](T-182-krillion-season.md) | P2 · Add Krillion statistics, recaps and reminders | M | T-181, T-175 | todo |
| [T-183](T-183-channel-panels.md) | P2 · Add a persistent app panel to a channel | M | T-179, T-180, T-149 | todo |
| [T-184](T-184-minecraft-status.md) | P2 · Show Minecraft status in a channel panel | M | T-183 | todo |
| [T-185](T-185-minecraft-actions.md) | P2 · Manage a Minecraft world with approved actions | M | T-184 | todo |
| [T-186](T-186-bot-resource-access.md) | P3 · Allow scoped history, files and typing | M | T-171, T-172, T-162 | todo |
| [T-187](T-187-bot-speaking.md) | P3 · Play audio from a visible send-only bot | M | T-170, T-145 | todo |
| [T-188](T-188-bot-audio-pipe.md) | P3 · Stream audio from another language | S | T-187, T-177 | todo |
| [T-189](T-189-one-more.md) | P3 · Fill a roster and start a game or watch night | M | T-179, T-180, T-175 | todo |
| [T-190](T-190-personal-tools.md) | P3 · Pair one personal control with the desktop | M | T-189 | todo |
| [T-191](T-191-activity-templates.md) | P3 · Share reusable setups across servers | M | T-189, T-171 | todo |

## Review follow-ups — 2026-11-09

From a full review of the plan and the code at `d861a0a`. Findings were
traced by reading the code and not reproduced; each task starts by writing
the failing test. T-081 to T-088 are the voice path, T-089 and T-101 the
client transport, T-090 to T-094 the server, T-095 and T-096 the desktop
app, T-097 and T-098 release and deployment, T-099 the plan itself and
T-100 the open screen-share decision. Phase is in each task file.

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-081](T-081-media-pump-independence.md) | Keep voice datagrams flowing while control commands are pending | M | T-041, T-060 | awaiting-acceptance |
| [T-082](T-082-talk-burst-boundaries.md) | Correct talk-burst boundaries for voice activation and gate close | S | T-052, T-041 | awaiting-acceptance |
| [T-083](T-083-playback-pacing-lag-recovery.md) | Bounded playback latency: ring-level pacing, jitter lag recovery | M | T-015, T-041, T-082 | awaiting-acceptance |
| [T-084](T-084-device-reopen-retry.md) | Retry failed device reopens during a call | S | T-010, T-041, T-054, T-083 | awaiting-acceptance |
| [T-085](T-085-mute-fail-closed-shortcuts.md) | Mute fails closed; global shortcuts are never dropped | M | T-041, T-058 | awaiting-acceptance |
| [T-086](T-086-connection-identity-track-reuse.md) | Own connection id in Welcome; receivers survive track id reuse | M | T-081, T-082 | awaiting-acceptance |
| [T-087](T-087-input-stuck-key-reconcile.md) | PTT cannot stick: XI 2.1 and physical-state reconcile | S | T-048, T-049, T-050 | awaiting-acceptance |
| [T-088](T-088-capture-channel-voiceio-frames.md) | Capture channel selection and whole-frame ring transfers | S | T-010, T-054 | awaiting-acceptance |
| [T-089](T-089-reconnect-policy.md) | Reconnect policy: retryable errors, address fallback, backoff, stale cache | M | T-060, T-081, T-086 | awaiting-acceptance |
| [T-090](T-090-authorization-gaps.md) | Authorization gaps: overrides, role edits, voice seats, owner | M | T-022, T-025, T-030, T-061 | done |
| [T-091](T-091-dm-welcome-fanout-limits.md) | Bound DMs, Welcome size and fan-out | M | T-028, T-024, T-061 | awaiting-acceptance |
| [T-092](T-092-transfer-listener-limits.md) | Stream attachments, bound listeners, retire the spike default | M | T-027, T-033, T-066 | done |
| [T-093](T-093-session-revocation.md) | Session revocation, logout and expiry | S | T-021, T-061 | awaiting-acceptance |
| [T-094](T-094-server-event-correctness.md) | Member events, deleted content, cache races, media lock | M | T-024, T-025, T-026, T-029, T-091 | done |
| [T-095](T-095-desktop-shell-hardening.md) | Desktop shell: capabilities, lints, locks, scaffold leftovers | M | T-042, T-085 | awaiting-acceptance |
| [T-096](T-096-chat-history-notices-redaction.md) | Chat history robustness, user-visible notices, export redaction | M | T-045A, T-076, T-095 | awaiting-acceptance |
| [T-097](T-097-release-pipeline-gating.md) | Gate releases: main only, tested commit, isolated signing, provenance | M | T-057, T-034 | awaiting-acceptance |
| [T-098](T-098-deploy-ci-hygiene.md) | Deploy and CI hygiene: fail-closed checks, compose/NGINX limits, backups | M | T-034, T-001 | awaiting-acceptance |
| [T-099](T-099-plan-doc-reconciliation.md) | Reconcile the plan with the code; acceptance status page | S | — | awaiting-acceptance |
| [T-100](T-100-screen-share-backend-decision.md) | Decide the screen-share backend before adaptive bitrate | M | T-070, T-071, T-072 | done |
| [T-101](T-101-router-tolerance-parser-fuzzing.md) | Router tolerates what the protocol allows; fuzz the real parsers | M | T-004, T-061 | done |

Opened by T-095 for the shell business logic and download checks it did not
move:

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-102](T-102-client-core-notification-policy.md) | Notification policy moves to ss-client-core | M | T-095 | done |
| [T-103](T-103-client-core-voice-following.md) | Voice membership reconciliation moves to ss-client-core | M | T-084, T-089, T-095 | done |
| [T-104](T-104-download-provenance-marks.md) | Mark saved downloads as coming from the internet | S | T-095, T-096 | awaiting-acceptance |
| [T-105](T-105-shell-permission-projections.md) | Remaining permission projections use ss-client-core authority | S | T-095, T-096 | in-progress |

Opened by T-099 for decisions the review waves left to the maintainer and
follow-ups their notes named but no task owned. T-111 to T-114 are
the follow-ups wave 6 found, T-115 and T-116 those of wave 7, T-117 and T-118 the code
follow-ups of T-106's answers:

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-106](T-106-review-decisions.md) | Decide the questions the review waves left open | S | — | done |
| [T-107](T-107-client-transport-cli-followups.md) | Client transport and CLI follow-ups from the review waves | M | T-089, T-101 | done |
| [T-108](T-108-desktop-followups.md) | Desktop follow-ups from the review waves | S | T-096, T-105 | awaiting-acceptance |
| [T-109](T-109-server-followups.md) | Server follow-ups from the review waves | S | T-094 | done |
| [T-110](T-110-ci-release-followups.md) | CI, fuzzing and release follow-ups | S | T-097, T-098 | awaiting-acceptance |
| [T-111](T-111-windows-signing-job.md) | Sign Windows releases in their own job | M | T-110 | awaiting-acceptance |
| [T-112](T-112-channel-welcome-budget.md) | Cap channels so one member cannot fill the Welcome | S | T-109 | done |
| [T-113](T-113-mention-count-at-sign-in.md) | Count a mention once when it arrives during sign-in | S | T-107, T-109 | done |
| [T-114](T-114-migration-rebuild-trigger.md) | Rebuild the server when a migration is added | S | T-109 | done |
| [T-115](T-115-default-ports-agree.md) | Make the default ports agree | S | T-064, T-092 | awaiting-acceptance |
| [T-116](T-116-no-frames-before-welcome.md) | Send nothing to a connection before its Welcome | S | T-113 | done |
| [T-117](T-117-linux-realtime-audio.md) | Real-time voice priority on Linux through rtkit | S | T-083, T-106 | awaiting-acceptance |
| [T-118](T-118-capture-input-counts.md) | Show real capture inputs and open their full channel count | S | T-088, T-106 | awaiting-acceptance |
| [T-119](T-119-server-local-names.md) | Let members name a server for themselves | M | — | in-progress |
| [T-120](T-120-custom-emoji-server.md) | Let a server add custom emoji: server and protocol | L | — | done |
| [T-121](T-121-desktop-emoji-sync-and-cache.md) | Custom emoji in the desktop app: set sync and image cache | L | T-120 | awaiting-acceptance |
| [T-122](T-122-emoji-catalog.md) | The full standard emoji catalog, generated from a pinned source | M | T-120 | done |
| [T-123](T-123-reactions-server.md) | React to messages: server and protocol | L | — | done |
| [T-124](T-124-emoji-in-chat.md) | Custom emoji in chat messages and the `:` suggestions | M | T-121, T-122 | awaiting-acceptance |
| [T-125](T-125-emoji-picker.md) | The emoji picker, with adding and removing custom emoji | L | T-121, T-122 | awaiting-acceptance |
| [T-126](T-126-manage-emoji-page.md) | Manage emoji page, emoji limits and the emoji and reaction role permissions | M | T-121 | awaiting-acceptance |
| [T-127](T-127-reactions-desktop.md) | Reactions in the desktop app: counters, Add reaction, who reacted, the toast and the limits | L | T-123, T-125 | awaiting-acceptance |
| [T-128](T-128-unify-emoji-set-access.md) | One emoji set for chat, the picker and the Manage emoji page | S | T-124, T-125, T-126 | done |
| [T-129](T-129-real-app-pass-fixes.md) | Fixes from the real-app pass of custom emoji and reactions | S | T-127, T-128 | awaiting-acceptance |
| [T-130](T-130-emoji-follow-ups.md) | Emoji and reaction follow-ups: tone in the `:` suggestions and three proofs | S | T-125, T-127 | done |

Tasks that edit the same files are chained through "Depends on" so they do
not run at once: T-082 → T-083 → T-084 share the voice worker; T-081 →
T-086 → T-089 share the client connection; T-085 → T-095 → T-096 share the
shell command modules; T-091 → T-094 share the server connection loop.
T-090, T-091 and T-093 all touch `ss-server` permission and auth code;
run at most two of the server tasks at a time.

## Architecture review follow-ups

The [13 December plan](../06-architecture-review.md) prioritizes these
tasks alongside T-087, T-018 and T-069. A merged implementation may feed
the next task while its hands-on checks remain open. Keep platform results
and decisions in the [acceptance matrix](ACCEPTANCE.md).

| ID | Task | Size | Depends on | Status |
|---|---|---|---|---|
| [T-131](T-131-linux-desktop-release-defaults.md) | Make experimental Linux desktop packages opt-in | S | T-075, T-097 | done |
| [T-132](T-132-desktop-snapshot-ordering.md) | Prevent stale server summaries from overwriting newer state | S | T-043, T-089 | done |
| [T-133](T-133-linux-profile-vault.md) | Store and reopen profile keys on Linux | M | T-043, T-131 | done |
| [T-134](T-134-linux-profile-recovery.md) | Support profile backups and qualify Linux desktop builds | M | T-133 | awaiting-acceptance |
| [T-135](T-135-profile-sign-in-guidance.md) | Align the architecture, guides and interaction plan with profile sign-in | S | T-043, T-131 | done |
| [T-136](T-136-installed-call-recovery.md) | Verify an hour-long call from invitation through recovery | S | T-074, T-076, T-084, T-085, T-087, T-089, T-132 | todo |
| [T-137](T-137-versioned-client-views.md) | Publish versioned client views and scoped change events | M | T-089, T-127, T-130, T-132 | done |
| [T-138](T-138-scoped-desktop-refresh.md) | Refresh only the desktop views affected by a change | M | T-137 | done |
| [T-139](T-139-welcome-size-coverage.md) | Measure the complete Welcome with live video tracks | S | T-074, T-112, T-116, T-121 | done |
| [T-140](T-140-paged-welcome-server.md) | Negotiate a bounded Welcome and serve authorized pages | M | T-139 | done |
| [T-141](T-141-paged-welcome-client.md) | Merge member and track pages with live client events | M | T-138, T-140 | done |
| [T-142](T-142-portable-profile-policy.md) | Move membership and profile selection rules into Rust client core | M | T-134 | done |
| [T-143](T-143-onboarding-transitions.md) | Make onboarding transitions explicit and testable | M | T-135, T-138, T-142 | done |
| [T-144](T-144-invitation-first-trial.md) | Compare invitation-first entry with profile-first setup | S | T-143 | awaiting-acceptance |
| [T-145](T-145-moderator-move-state.md) | Preserve voice state during moderator moves | M | T-085, T-103, T-141 | done |
| [T-146](T-146-live-history-pages.md) | Load chat history during live activity | M | T-096, T-138 | done |
| [T-147](T-147-installed-call-preparation.md) | Prepare installed-call validation | S | T-076, T-087, T-141 | todo |
| [T-148](T-148-live-server-settings.md) | Live server settings and conflict handling (#156) | L | T-056F, T-127, T-138 | done |
| [T-149](T-149-voice-room-chat.md) | Text chat in voice rooms (#101) | L | T-044, T-045C, T-055, T-065, T-146 | done |
| [T-150](T-150-chat-first-voice-rooms.md) | Server welcome and voice room navigation (#103) | M | T-149 | done |
| [T-151](T-151-watch-screen-shares.md) | Show live shares and Watch on member rows (#102) | M | T-073, T-141 | done |
| [T-152](T-152-customize-server-welcome.md) | Customize the server welcome page | L | T-148, T-150 | done |
| [T-153](T-153-display-settings.md) | Display settings (#155) | L | T-042, T-126, T-127, T-152 | done |
| [T-154](T-154-microphone-controls.md) | Simplify microphone controls and voice terminology (#105, #131) | M | T-058, T-087, T-150 | done |
| [T-155](T-155-notification-sounds.md) | Individual notification sounds (#111) | M | T-055, T-102, T-153 | done |
| [T-156](T-156-sound-design.md) | Redesign notification sounds (#110) | M | T-041, T-051, T-055 | done |
| [T-157](T-157-share-picker.md) | Choose a screen or window (#107) | M | T-071, T-073, T-153 | done |
| [T-158](T-158-embedded-viewer-decision.md) | Decide how to embed watched shares (#100) | M | T-072, T-100, T-150, T-151 | done |
| [T-159](T-159-in-room-viewer.md) | Watch shares in the room (#104) | L | T-150, T-151, T-158 | awaiting-acceptance |
| [T-160](T-160-live-diagnostics.md) | Live diagnostics and private support reports (#106) | L | T-063, T-076, T-096, T-159 | awaiting-acceptance |
| [T-161](T-161-chat-media.md) | Media previews and file cards in chat and DMs (#112) | L | T-045C, T-149, T-153 | awaiting-acceptance |
| [T-162](T-162-upload-retention.md) | Retention for uploaded files (#97) | L | T-027, T-148, T-161 | awaiting-acceptance |
| [T-163](T-163-upload-storage.md) | Upload storage and manual cleanup (#98) | L | T-027, T-032, T-056B, T-090, T-161 | awaiting-acceptance |
| [T-164](T-164-inline-composer-emoji.md) | Custom emoji while writing and editing (#157) | L | T-045B, T-124, T-125, T-128 | awaiting-acceptance |
| [T-165](T-165-text-moderation.md) | Text timeouts and channel slow mode (#83) | M | T-026, T-056G, T-090, T-123, T-149 | awaiting-acceptance |
| [T-192](T-192-invitation-first.md) | P0 · Join from an invitation and land on Welcome | L | T-143, T-150, T-152 | awaiting-acceptance |
| [T-193](T-193-preferred-server.md) | P0 · Opt in to a preferred server on launch | M | T-143, T-150, T-153 | awaiting-acceptance |
| [T-203](T-203-invitation-links.md) | P0 · Open a server invitation from a link | L | T-056A, T-192, T-193 | awaiting-acceptance |
| [T-204](T-204-server-verification.md) | P0 · Check server identity without a fingerprint exchange | M | T-192, T-193 | awaiting-acceptance |
| [T-205](T-205-first-profile.md) | P1 · Simplify first profile and username setup | M | T-192 | awaiting-acceptance |
| [T-206](T-206-first-voice.md) | P1 · Check a headset before the first call | M | T-051, T-154, T-192 | awaiting-acceptance |
| [T-207](T-207-download-to-join.md) | P1 · Resume an invitation after installing Sideband | M | T-075, T-203 | awaiting-acceptance |
| [T-208](T-208-connection-troubleshooting.md) | P0 · Help guests troubleshoot a failed connection | M | T-203, T-204, T-205 | awaiting-acceptance |
| [T-209](T-209-report-a-problem.md) | P1 · Report a problem with a local diagnostic snapshot | M | T-076, T-160 | awaiting-acceptance |

## Dependency graph

<!-- plan-index:graph:start -->
<!-- Generated by `scripts/plan-index.py` from the tables above; run `just plan-index`. -->
```mermaid
flowchart TD
    T001 --> T002
    T001 --> T003
    T002 & T003 --> T004
    T003 --> T010
    T010 --> T011
    T010 --> T012
    T010 --> T013
    T003 --> T014
    T014 --> T015
    T004 --> T016
    T010 & T014 & T015 & T016 --> T017
    T017 & T081 & T082 & T083 & T084 --> T018
    T013 & T054 --> T019
    T003 --> T020
    T004 & T020 --> T021
    T020 --> T022
    T021 & T022 --> T023
    T021 --> T024
    T016 & T022 & T024 --> T025
    T023 & T024 --> T026
    T026 --> T027
    T026 --> T028
    T026 --> T029
    T022 & T024 & T025 --> T030
    T026 --> T031
    T021 --> T032
    T004 & T032 --> T033
    T032 --> T034
    T004 & T021 & T023 & T024 & T026 --> T040
    T010 & T015 & T025 & T040 --> T041
    T040 --> T042
    T042 --> T043
    T041 & T042 --> T044
    T027 & T029 & T042 --> T045
    T026 & T042 --> T045A
    T045A --> T045B
    T027 & T029 & T045A --> T045C
    T028 & T045A --> T046
    T003 --> T047
    T047 --> T048
    T047 --> T049
    T047 --> T050
    T041 & T044 & T047 --> T051
    T010 & T014 --> T052
    T010 --> T053
    T013 & T053 --> T054
    T041 & T042 --> T055
    T023 & T030 & T031 & T042 --> T056
    T030 & T042 --> T056A
    T030 & T042 --> T056B
    T031 & T042 --> T056C
    T023 & T042 --> T056D
    T022 & T023 & T042 --> T056E
    T021 & T022 & T027 & T042 --> T056F
    T030 & T042 & T056E --> T056G
    T042 & T075 --> T057
    T044 & T047 & T051 --> T058
    T053 --> T059
    T024 & T025 & T040 & T041 --> T060
    T021 & T022 & T026 & T027 & T029 & T030 & T031 --> T061
    T017 & T025 & T026 --> T062
    T032 & T041 & T044 & T076 --> T063
    T034 & T057 --> T064
    T026 & T045A & T045B --> T065
    T033 & T061 --> T066
    T061 --> T067
    T061 --> T068
    T034 & T062 --> T069
    T004 & T025 --> T070
    T041 & T070 --> T071
    T070 & T071 --> T072
    T044 & T071 & T072 --> T073
    T070 & T071 & T072 & T100 --> T074
    T042 --> T075
    T043 & T044 & T051 & T058 & T075 --> T076
    T021 & T022 & T026 & T064 --> T080
    T041 & T060 --> T081
    T041 & T052 --> T082
    T015 & T041 & T082 --> T083
    T010 & T041 & T054 & T083 --> T084
    T041 & T058 --> T085
    T081 & T082 --> T086
    T048 & T049 & T050 --> T087
    T010 & T054 --> T088
    T060 & T081 & T086 --> T089
    T022 & T025 & T030 & T061 --> T090
    T024 & T028 & T061 --> T091
    T027 & T033 & T066 --> T092
    T021 & T061 --> T093
    T024 & T025 & T026 & T029 & T091 --> T094
    T042 & T085 --> T095
    T045A & T076 & T095 --> T096
    T034 & T057 --> T097
    T001 & T034 --> T098
    T099
    T070 & T071 & T072 --> T100
    T004 & T061 --> T101
    T095 --> T102
    T084 & T089 & T095 --> T103
    T095 & T096 --> T104
    T095 & T096 --> T105
    T089 & T101 --> T107
    T096 & T105 --> T108
    T094 --> T109
    T097 & T098 --> T110
    T110 --> T111
    T109 --> T112
    T107 & T109 --> T113
    T109 --> T114
    T064 & T092 --> T115
    T113 --> T116
    T083 & T106 --> T117
    T088 & T106 --> T118
    T119
    T120 --> T121
    T120 --> T122
    T121 & T122 --> T124
    T121 & T122 --> T125
    T121 --> T126
    T123 & T125 --> T127
    T124 & T125 & T126 --> T128
    T127 & T128 --> T129
    T125 & T127 --> T130
    T075 & T097 --> T131
    T043 & T089 --> T132
    T043 & T131 --> T133
    T133 --> T134
    T043 & T131 --> T135
    T074 & T076 & T084 & T085 & T087 & T089 & T132 --> T136
    T089 & T127 & T130 & T132 --> T137
    T137 --> T138
    T074 & T112 & T116 & T121 --> T139
    T139 --> T140
    T138 & T140 --> T141
    T134 --> T142
    T135 & T138 & T142 --> T143
    T143 --> T144
    T085 & T103 & T141 --> T145
    T096 & T138 --> T146
    T076 & T087 & T141 --> T147
    T056F & T127 & T138 --> T148
    T044 & T045C & T055 & T065 & T146 --> T149
    T149 --> T150
    T073 & T141 --> T151
    T148 & T150 --> T152
    T042 & T126 & T127 & T152 --> T153
    T058 & T087 & T150 --> T154
    T055 & T102 & T153 --> T155
    T041 & T051 & T055 --> T156
    T071 & T073 & T153 --> T157
    T072 & T100 & T150 & T151 --> T158
    T150 & T151 & T158 --> T159
    T063 & T076 & T096 & T159 --> T160
    T045C & T149 & T153 --> T161
    T027 & T148 & T161 --> T162
    T027 & T032 & T056B & T090 & T161 --> T163
    T045B & T124 & T125 & T128 --> T164
    T026 & T056G & T090 & T123 & T149 --> T165
    T031 & T080 --> T166
    T031 --> T167
    T056C & T166 & T167 --> T168
    T080 & T090 --> T169
    T165 & T169 --> T170
    T148 & T168 & T170 --> T171
    T170 --> T172
    T146 & T161 & T162 & T168 --> T173
    T167 & T173 --> T174
    T155 & T174 --> T175
    T141 & T166 & T170 --> T176
    T172 & T176 --> T177
    T168 & T177 --> T178
    T171 & T173 & T177 --> T179
    T137 & T173 & T177 --> T180
    T179 & T180 --> T181
    T175 & T181 --> T182
    T149 & T179 & T180 --> T183
    T183 --> T184
    T184 --> T185
    T162 & T171 & T172 --> T186
    T145 & T170 --> T187
    T177 & T187 --> T188
    T175 & T179 & T180 --> T189
    T189 --> T190
    T171 & T189 --> T191
    T143 & T150 & T152 --> T192
    T143 & T150 & T153 --> T193
    T070 & T071 & T074 & T157 --> T196
    T074 & T157 & T159 --> T197
    T159 & T196 --> T198
    T157 & T159 & T196 --> T199
    T159 & T197 & T198 --> T200
    T056A & T192 & T193 --> T203
    T192 & T193 --> T204
    T192 --> T205
    T051 & T154 & T192 --> T206
    T075 & T203 --> T207
    T203 & T204 & T205 --> T208
    T076 & T160 --> T209
```
<!-- plan-index:graph:end -->

## Parallelization waves

What can run concurrently once its row's dependencies are done: wave 1 has no
dependencies, every other task sits one wave after its latest dependency.
The generator uses the tables above and ignores status. Use the
[current work order](#current-work-order) to decide what runs next.

<!-- plan-index:waves:start -->
<!-- Generated by `scripts/plan-index.py` from the tables above; run `just plan-index`. -->
| Wave | Tasks runnable in parallel |
|---|---|
| 1 | T-001, T-099, T-106, T-119, T-120, T-123 |
| 2 | T-002, T-003, T-121, T-122 |
| 3 | T-004, T-010, T-014, T-020, T-047, T-124, T-125, T-126 |
| 4 | T-011, T-012, T-013, T-015, T-016, T-021, T-022, T-048, T-049, T-050, T-052, T-053, T-127, T-128 |
| 5 | T-017, T-023, T-024, T-032, T-054, T-059, T-087, T-129, T-130 |
| 6 | T-019, T-025, T-026, T-033, T-034, T-088 |
| 7 | T-027, T-028, T-029, T-030, T-031, T-040, T-062, T-070, T-098, T-118 |
| 8 | T-041, T-042, T-061, T-069, T-167 |
| 9 | T-043, T-044, T-045, T-045A, T-055, T-056, T-056A, T-056B, T-056C, T-056D, T-056E, T-056F, T-060, T-066, T-067, T-068, T-071, T-075, T-082, T-090, T-091, T-093, T-101 |
| 10 | T-045B, T-045C, T-046, T-051, T-056G, T-057, T-072, T-081, T-083, T-092, T-094 |
| 11 | T-058, T-064, T-065, T-073, T-084, T-086, T-097, T-100, T-109, T-117, T-156, T-164 |
| 12 | T-018, T-074, T-076, T-080, T-085, T-089, T-110, T-112, T-114, T-115, T-131 |
| 13 | T-063, T-095, T-107, T-111, T-132, T-133, T-135, T-166, T-169 |
| 14 | T-096, T-102, T-103, T-113, T-134, T-136, T-137, T-168 |
| 15 | T-104, T-105, T-116, T-138, T-142 |
| 16 | T-108, T-139, T-143, T-146, T-148 |
| 17 | T-140, T-144, T-149 |
| 18 | T-141, T-150, T-165 |
| 19 | T-145, T-147, T-151, T-152, T-154, T-170 |
| 20 | T-153, T-158, T-171, T-172, T-176, T-187, T-192 |
| 21 | T-155, T-157, T-159, T-161, T-177, T-193, T-205, T-206 |
| 22 | T-160, T-162, T-163, T-178, T-188, T-196, T-197, T-203, T-204 |
| 23 | T-173, T-186, T-198, T-199, T-207, T-208, T-209 |
| 24 | T-174, T-179, T-180, T-200 |
| 25 | T-175, T-181, T-183 |
| 26 | T-182, T-184, T-189 |
| 27 | T-185, T-190, T-191 |
<!-- plan-index:waves:end -->

Release gate: T-018 must record a "go" before voice quality is approved for
a stable/public release. UI work, packaging and labelled test builds proceed
now. If T-018 changes voice parameters, update `ss-core` defaults and
`02-protocol.md` §4 together. See the delivery order for
[installed calls](../06-architecture-review.md) and [Apps](../07-sideband-apps.md).
