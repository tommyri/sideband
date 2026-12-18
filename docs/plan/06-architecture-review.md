# From invitation to a reliable call

Implementation plan from the 13 December 2026 review of `3c9d475`.
The next milestone is a complete call between friends. A new member can
join by invitation, send a message, speak for an hour and return after an
outage with the right room, draft and microphone state.

Keep the single server, SQLite, opaque media forwarding, independent QUIC
audio pump and native Rust audio path. Keep the compact voice dock and
separate chat and voice recovery states. Revisit capacity and codec choices
using the measurements below.

## Current priorities

**18 December · Help during a private trial.** A guest can now
[recover from a connection failure](tasks/T-208-connection-troubleshooting.md)
and share a short explanation without disclosing their invitation or
address. [Report a problem](tasks/T-209-report-a-problem.md) freezes a
separate local snapshot from Help or Diagnostics. Only an explicit choice
includes the author’s note. Neither action sends anything automatically.
The [Windows-first trial](../alpha-test-checklist.md#connection-help-and-problem-reports)
is the remaining check with friends.

**18 December · Before installation.** [Resume an invitation](tasks/T-207-download-to-join.md)
and the matching website guide passed a two-origin rehearsal with simulated
Windows and macOS downloads. The website receives only the public commit.
Until a paired alpha includes the reviewed download site, the host supplies
the installer. Start the clean-machine trial on Windows x64. Track
[installation time and time to first message](../alpha-test-checklist.md#install-from-an-invitation) separately.

**18 December · Before the first call.** The invitation and verification
changes landed in `4b88676`. [First profile setup](tasks/T-205-first-profile.md)
now combines both names and confirmation. The [first headset check](tasks/T-206-first-voice.md)
runs locally from Welcome or Audio. Both passed automated checks at the
compact and desktop sizes. Start [installed testing](tasks/ACCEPTANCE.md)
on a Windows gaming PC. Measure an unaided join through the first message,
switch to a USB headset and verify two-way voice with a friend.

**17 December · From a link to a first conversation.** The approved
[clickable invitation](tasks/T-203-invitation-links.md) and
[server verification](tasks/T-204-server-verification.md) flows share a
destination check. An invitation carries the identity the host already trusts.
The app checks it at discovery and again on Join. A first visit by address
alone has a separate trust decision for self-signed servers. Conflicts stop
sign-in. Test both routes through Welcome with Windows guests first.
The [download handoff](tasks/T-207-download-to-join.md) also needs a reviewed
distribution target. Keep installation time, first message and two-way
voice separate in the [guest trial](notes/invitation-trial.md#participant-results).

**16 December · Getting friends into Sideband.** The maintainer chose
invitation-first entry and optional auto-connect to one saved server and
profile on this device. The [approved walkthroughs](notes/invitation-trial.md#figcraft-walkthroughs)
cover T-192 and T-193. Both land on Welcome with voice off and no channel open.
The [macOS test](notes/invitation-trial.md#implemented-path-on-16-december)
covered first join and a persisted greeting. Continue the [installed invitation](../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation)
and [startup checks](../alpha-test-checklist.md#preferred-server-on-launch) on the remaining devices.
[T-144](tasks/T-144-invitation-first-trial.md) still needs first-time guest
results. The [earlier simulation](notes/invitation-trial.md#simulated-comparison)
predates the current Welcome page.

**T-134 awaits installed checks.** Linux profile creation, reopening,
pairing, backup and restore passed with GNOME Keyring in an isolated
environment. The approved sign-in guidance is in place. Verify deb and
AppImage on Ubuntu 24.04 x64, including transfer to and from another OS.
Keep Linux desktop releases opt-in pending qualification and maintainer approval.

**T-087 awaits a listening peer.** Its Xvfb grab test passed. Keep the
[platform checks](tasks/ACCEPTANCE.md) open until a peer verifies that
transmission stops on installed builds.

**T-138 is complete.** The desktop now consumes versioned view changes.
For 100 changes the [reaction fixture](tasks/T-132-desktop-snapshot-ordering.md#reaction-baseline-for-t-138)
went from 100 directory reads to two in T-132 and zero in T-138. Only
the open conversation was read, twice.

**T-139 is complete.** The [loopback measurements](tasks/T-139-welcome-size-coverage.md#measurements)
reproduced a legacy refusal at the guild limits. With 18 grants per seeded
member, a visible screen share left the reply 50,350 bytes over the limit
after all DMs were deferred. The same viewer could sign in with the room
hidden. The eight-member group signed in throughout.

**T-140 is complete.** The server supports opt-in paging. With the same 18 grants
and screen share, the [negotiated sign-in](tasks/T-140-paged-welcome-server.md#measurements)
kept all 100 DMs in a 399,931-byte first reply. Nine pages completed the
roster and video state.

**T-141 is complete.** Rust member clients now negotiate paging. The
[client checks](tasks/T-141-paged-welcome-client.md#verification) cover
the legacy refusal, the same sign-in with paging, live changes during
delayed pages and voice recovery through repeated outages. Clients and
servers that do not negotiate paging retain the legacy size limit.

**T-142 moved profile rules to client core.** The
[fixture comparison](tasks/T-142-portable-profile-policy.md#verification)
matched all prior outcomes. New checks cover a refused reconnect and a
paired computer changing the next default during a live session.

**T-143 is complete.** The desktop accepts one join at a time and ignores
late responses after cancellation or a server switch. The
[installed macOS check](tasks/T-143-onboarding-transitions.md#verification)
covered invitation retry, chat before microphone setup and sign-in after
restart. T-144 can use this profile-first journey as its baseline.

**15 December follow-ups.** [T-145](tasks/T-145-moderator-move-state.md#verification)
verified that moderator moves preserve live deafen and leave the member
muted in the final room. [T-146](tasks/T-146-live-history-pages.md#verification)
verified that history pages merge with live edits, reactions and deletions.
The combined `just check` run passed 1,145 Rust tests with 10 ignored.
The ignored two-minute outage test passed separately. `just check-deps`
also passed.
[T-148](tasks/T-148-live-server-settings.md#verification) added live settings
and per-field review. [T-149](tasks/T-149-voice-room-chat.md#verification)
added text chat in voice rooms. On 15 December 2026 the combined verification
passed 1,162 Rust tests with 10 ignored, 593 frontend tests and 68 Playwright
tests. The server checks used local clients. Browser checks used the desktop
bridge fixture at 760 × 600 and 1440 × 900. The participant trial and
installed tests remain separate.
[T-147](tasks/T-147-installed-call-preparation.md)
prepares the two-person session. T-136 owns the installed results.

Book the listening group and VPS early. T-069 can run on the current server.

Priority determines what to pick when more than one task is ready.
The [task index](tasks/INDEX.md#architecture-review-follow-ups) records
dependencies and status. A row below describes the order within one area.
Independent work can proceed while another area waits for hardware,
evidence or a maintainer decision.

| Priority | Work in order | Evidence for completion |
|---|---|---|
| **P0 · First join** | [T-192](tasks/T-192-invitation-first.md) carry an invitation through verification, profile creation or restore and confirmation | Welcome offers a permitted first conversation. Acknowledged delivery prompts backup for a new profile. |
| **P0 · Returning member** | [T-193](tasks/T-193-preferred-server.md) opt in on Welcome or in Personal settings | A cold launch opens the chosen server’s Welcome page. Cancellation and failed trust leave the member in control. |
| **P0 · Restore first-run access** | [T-131](tasks/T-131-linux-desktop-release-defaults.md) make Linux desktop packages opt-in → [T-133](tasks/T-133-linux-profile-vault.md) implement the credential store → [T-134](tasks/T-134-linux-profile-recovery.md) support backups and qualify both packages | A clean deb and AppImage installation can join, restart and restore the same membership. Linux server releases continue unchanged. |
| **P0 · Keep the microphone under user control** | [T-087](tasks/T-087-input-stuck-key-reconcile.md) reconcile lost releases and verify packaged behavior on each backend | A remote listener confirms silence after release, including across grabs, sleep and input loss. |
| **P0 · Preserve the latest desktop state** | [T-132](tasks/T-132-desktop-snapshot-ordering.md) guard all server summary refreshes | An older snapshot cannot undo a disconnect, removal or profile switch. |
| **P0 · Respect voice controls during moves** | [T-145](tasks/T-145-moderator-move-state.md) follow the current seat and preserve live deafen | The final destination wins, the microphone stays muted and a removed seat stays absent. |
| **P1 · Keep chat history usable** | [T-146](tasks/T-146-live-history-pages.md) merge pages during live activity | A busy channel loads on the first response without undoing edits, reactions or deletions. |
| **P1 · Prepare installed checks** | [T-147](tasks/T-147-installed-call-preparation.md) prepare the T-136 checklist, evidence record and preflight | A dry run identifies missing checks and keeps all hands-on results open. |
| **P1 · Verify a real call** | [T-136](tasks/T-136-installed-call-recovery.md) run the installed journey. [T-018](tasks/T-018-spike-evaluation.md) owns the blind comparison. [T-069](tasks/T-069-vps-load-validation.md) owns load and soak tests. | Separate evidence for call recovery, listening quality and server capacity. See the thresholds below. |
| **P1 · Reduce desktop refresh work** | [T-137](tasks/T-137-versioned-client-views.md) version Rust views → [T-138](tasks/T-138-scoped-desktop-refresh.md) subscribe by account and view | 100 reaction changes cause zero full server, directory or roster reads. A missed event still recovers. |
| **P1 · Correct sign-in instructions** | [T-135](tasks/T-135-profile-sign-in-guidance.md) align the architecture, instructions and active walkthroughs | A tester can follow the profile flow without encountering a retired password step. |
| **P2 · Bound sign-in work** | [T-139](tasks/T-139-welcome-size-coverage.md) measure production envelopes → [T-140](tasks/T-140-paged-welcome-server.md) negotiate paging → [T-141](tasks/T-141-paged-welcome-client.md) merge pages with live events | Negotiated login succeeds at the tested limits. Every frame fits 1 MiB and mixed-version behavior is covered. |
| **P2 · Simplify identity handling** | [T-142](tasks/T-142-portable-profile-policy.md) extract portable rules → [T-143](tasks/T-143-onboarding-transitions.md) model join and recovery transitions | Existing memberships, backups, conflict handling, keyboard navigation and trust decisions survive the change. |
| **Validate with guests** | [T-144](tasks/T-144-invitation-first-trial.md) compare revised routes with first-time guests | Record first-contact times, unaided completion, trust mistakes and backup completion separately from prototype clicks. |

## Evidence for the call milestone

1. Use the [testing-app evidence workflow](05-testing-app.md#evidence-workflow)
   and complete the relevant T-081 through T-085 checks before scoring a
   build. T-011, T-012, T-019 and T-048 through T-050 retain their platform
   checks. Run Mac and Windows sessions while Linux qualification proceeds.
   Leave the Linux results open until the same journey passes there.
2. In T-136, test a headset change, a dropped connection, a server restart
   and voice under competing screen traffic. Confirm exactly one restored
   seat per active account and exactly one copy of each queued message.
3. T-018 requires at least three listeners, a blind TeamSpeak 3 comparison
   and a recorded go/no-go. **Only a go clears the voice-quality release
   gate.** Labelled testing can continue while the verdict is pending.
4. T-069 requires a two-hour, 25-user VPS soak with zero forced disconnects,
   under 0.1% datagram drops and at most 10% RSS growth after warm-up.
   Run the 100-user headroom, stress and reconnect scenarios separately
   from listening trials on the same host.

Record build IDs, measurements and remaining failures in the owning task
or its linked notes. Update only the exercised [acceptance cells](tasks/ACCEPTANCE.md).
Existing security, signing and installation checks remain in force.

## Regression checks

Run the [standard checks](04-conventions.md#testing) for each change.
Use these focused checks during implementation.

| Tasks | Reproducible check |
|---|---|
| T-132, T-137, T-138 | Run `pnpm exec vitest run` in `apps/desktop` with delayed bridge responses. Compare command counts and bytes on the same fixture and build mode. |
| T-087, T-136 | Run `cargo test -p ss-input -p ss-client-core -p ss-audio --lib`. Test the native backends and remote listener separately. |
| T-139 to T-141 | Run `cargo test -p ss-server --test welcome_bound -- --nocapture` and `cargo test -p ss-server --test client_core`. |
| T-136, T-141 | Run `cargo test -p ss-server --test client_core two_minute_random_outages_leave_no_stuck_client_or_voice_tracks -- --ignored --exact` explicitly. The default suite skips it. |
| T-142 | Run `cargo test -p ss-client-core --lib profile::` for the portable rules and `cargo test -p socialspeak-desktop --lib profile::` for persistence, backup, pairing and relay integration. |
| T-143 | Run `pnpm run test:compact` in `apps/desktop` and repeat the join on installed builds with native credentials. |
| T-145 | Run `cargo test -p ss-client-core --lib voice::` and `cargo test -p ss-server --test client_core --test revocation --test voice_session --test moderation`. |
| T-146 | Run `cargo test -p ss-client-core --lib state::` and `cargo test -p ss-client-core --lib history` for overlapping pages, revocation and bounded retries. |

## Ownership and rollout

| Module | Responsibility after the changes |
|---|---|
| Rust client core | Connection generation, rights, membership, message order, unread counts and portable profile decisions |
| Tauri host | Native credential access, files, saved server directory, windows and typed command/event delivery |
| React workspace | Selected conversation, navigation, draft, focus, scroll position and visible panels |

Keep the legacy exchange available for rollback. Test both server modes
when changing the [paged sign-in contract](02-protocol.md#paged-sign-in).
The Rust client follows the ordering rules from T-138 for both modes.

T-143 records the shipped profile-first baseline. T-192 and T-193 describe
the chosen direction. Follow the [FigCraft workflow](../design/README.md#implementing-a-design)
before changing any design or user-facing behavior.
