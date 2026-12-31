# Acceptance matrix

Every hands-on check the plan still owes, on one page: what to do, which task
owns it, and on which platform. A task whose code is merged and whose only
open items are rows here has status `awaiting-acceptance` in
[INDEX.md](INDEX.md). Collected by T-099 on 2026-11-11 from every task file's
acceptance criteria and "Notes from implementation" at `0d0cb16`.

How to use it:

- The owning task file has the full steps; this page names them. Record
  results (build, OS version, hardware, outcome) in that task's notes, not
  here.
- When a cell passes, change it to `pass` here in the same commit. When every
  row of a task passes, set the task `done`.
- A failed check reopens the task (`in-progress`) or opens a new one.
- Order: T-081 to T-085 fix defects that would be scored as voice quality, so
  their rows come before listening tests and T-018. See the
  [installed call plan](../06-architecture-review.md#evidence-for-the-call-milestone).
  New rows marked open include planned work. Their task files state the
  prerequisites for starting each test.

Cells: `open` not run; `part` some evidence recorded in the task, not all;
`pass` done; `–` does not apply. "Two clients" means two machines, ideally
with the server on the VPS.

## Voice path and audio devices

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| Typing, sending, mark-read and mute during a call cause no dropout or jitter growth (two clients, remote server) | [T-081](T-081-media-pump-independence.md) | open | open | open | VPS |
| Lid closed ≥ 10 s in a call: reconnects within about 1 s | [T-081](T-081-media-pump-independence.md) | open | – | – | – |
| Server restart mid-call: voice back at `Connected`, missed messages arrive after | [T-081](T-081-media-pump-independence.md) | open | open | open | – |
| Congested uplink (100 kb/s link conditioner): latency stays bounded | [T-081](T-081-media-pump-independence.md) | open | open | open | – |
| VAD word onsets heard; speaking ring and attenuation clear between words | [T-082](T-082-talk-burst-boundaries.md) | open | open | open | – |
| PTT release and mute mid-word: the tail stops cleanly | [T-082](T-082-talk-burst-boundaries.md) | open | open | open | – |
| Screen share with VAD: lip sync does not drift over minutes | [T-082](T-082-talk-burst-boundaries.md) | open | open | open | – |
| Hour-long call: `playback.queueMs` about 25 ms or less, `overflow` stays 0 | [T-083](T-083-playback-pacing-lag-recovery.md) | open | open | open | – |
| 44.1 kHz USB output: queue in band, left and right correct | [T-083](T-083-playback-pacing-lag-recovery.md) | open | open | open | – |
| Apply, suppressor switch and headset replug during music: playback catches up; forced cuts are short dips, no click | [T-083](T-083-playback-pacing-lag-recovery.md) | open | open | open | – |
| AEC on speakers converges at least as well as before | [T-083](T-083-playback-pacing-lag-recovery.md) | open | open | open | – |
| Voice worker log shows MMCSS promotion | [T-083](T-083-playback-pacing-lag-recovery.md) | – | open | – | – |
| During a call, `chrt -p` on the `ss-client-voice` thread shows `SCHED_RR`; `workerRealtime` true | [T-117](T-117-linux-realtime-audio.md) | – | – | open | – |
| rtkit masked and stopped: the call still works, the log says "voice worker keeps normal priority" with the rtkit reason, `workerRealtimeError` set | [T-117](T-117-linux-realtime-audio.md) | – | – | open | – |
| USB headset unplug/replug script (8 steps), portable backend and Apple voice processing | [T-084](T-084-device-reopen-retry.md) | open | [T-011](T-011-audio-windows-verification.md) | [T-012](T-012-audio-linux-verification.md) | – |
| Mute while connecting to an unreachable second server; mute with the network off: dock, tray and peers agree | [T-085](T-085-mute-fail-closed-shortcuts.md) | open | open | open | – |
| Global PTT while history or a send is slow; rapid in-app PTT taps never stick; disconnect during a queued send does not rejoin voice | [T-085](T-085-mute-fail-closed-shortcuts.md) | open | open | open | – |
| One account on two devices: seat takeover survives a > 1 min outage; a single device rejoins after > 1 min offline | [T-086](T-086-connection-identity-track-reuse.md) | open | open | open | – |
| Server restart, ≥ 3 people rejoin in another order: rings and volume follow the right person; the desktop call stays up | [T-086](T-086-connection-identity-track-reuse.md) | open | open | open | – |
| Channel switched between `voice` and `low_latency` mid-call: old and new members hear each other | [T-086](T-086-connection-identity-track-reuse.md) | open | open | open | – |
| Two- or eight-input USB interface: the picker lists its real inputs; Input 1, Average, Input 2, switching mid-call, mono fallback logs `input=1` | [T-088](T-088-capture-channel-voiceio-frames.md), [T-118](T-118-capture-input-counts.md) | open | – | – | – |
| VoiceIO: left-only tone 10 min never swaps; overruns 0; 10 toggles keep memory flat; replug reopens on the new default | [T-088](T-088-capture-channel-voiceio-frames.md) | open | – | – | – |
| Broken IPv6 on a dual-stack host: connects in about 3 s | [T-089](T-089-reconnect-policy.md) | open | open | open | – |
| Server restart with > 30 clients behind one address: all reconnect | [T-089](T-089-reconnect-policy.md) | – | – | – | VPS |
| Removed server's token is refused; `ss-server user sessions revoke` drops a live client within 30 s, no reconnect loop | [T-093](T-093-session-revocation.md) | open | open | open | server |
| Audio start to speaking ring under 100 ms (two clients) | [T-044](T-044-channel-voice-ui.md) | open | open | open | – |
| Device switch mid-call under 1 s; loopback and cues listened to; permission denial; unplug/replug | [T-051](T-051-audio-settings-ui.md) | open | open | open | – |
| Apple voice processing mode from settings | [T-051](T-051-audio-settings-ui.md) | open | – | – | – |
| Diagnostics panel matches `ss-cli` stats on the same real call; hardware routes | [T-063](T-063-diagnostics.md) | open | open | open | – |
| Open and refocus Diagnostics from Build, Audio settings and Ctrl+Shift+D. Verify device changes, peer loss, two live streams, pop-out, reconnection, folder actions and a redacted ZIP. Compare CPU, underruns, audio and playback with the window open and closed. | [T-160](T-160-live-diagnostics.md) | open | open | open | – |
| Platform audio verification (latency, IAudioClient3, ducking, MMCSS; PipeWire properties, fallback) | [T-011](T-011-audio-windows-verification.md), [T-012](T-012-audio-linux-verification.md) | – | open | open | – |
| macOS acoustic round trip, AirPods, USB interface, stored "Don't Allow", VoiceIO A/B, timestamp decision | [T-019](T-019-audio-macos-acceptance.md) | open | – | – | – |
| Voice-quality release gate: blind A/B against TS3, latency, impairment, lock defaults (≥ 3 people) | [T-018](T-018-spike-evaluation.md) | open | open | open | VPS |
| 60-minute installed call with another machine, headset change, PTT, competing screen traffic, restart, one seat and intact draft on recovery | [T-136](T-136-installed-call-recovery.md) | open | open | open | VPS open |

## Push-to-talk and shortcuts

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| Mouse5 bound in a fullscreen game: PTT works and the game still gets it; release after a focus change never sticks | [T-048](T-048-input-windows.md) | – | open | – | – |
| `macos_ptt` denied-permission path, then grant; F13 and Mouse4 pass through in a fullscreen game; left/right modifiers | [T-049](T-049-input-macos.md) | open | – | – | – |
| Revoke Input Monitoring or enter a secure field while held: `Released`, clear state, no silent reopen | [T-049](T-049-input-macos.md) | open | – | – | – |
| X11 XI2, KDE Wayland, GNOME 48+, Hyprland `bindn`, Sway "unavailable", opt-in evdev (`crates/ss-input/linux.md`) | [T-050](T-050-input-linux.md) | – | – | open | – |
| Global-shortcut matrix per platform and desktop, then the common list (no bindings no listener, three actions, gaming, tray, password field, capture, revoke, reconnect) | [T-058](T-058-global-app-shortcuts.md) | open | open | open | – |
| On installed builds, run the [focus, sleep, unplug, grab and remapping checks](T-058-global-app-shortcuts.md#manual-acceptance-matrix). A peer confirms silence until a fresh press. | [T-087](T-087-input-stuck-key-reconcile.md) | open | open | open | – |
| PTT bound, Input Monitoring denied: grant it in System Settings, switch back to Sideband; "Listening" without a restart or a second prompt | [T-108](T-108-desktop-followups.md) | open | – | – | – |

## Desktop app

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| Onboarding script (6 steps: trust, invite, saved session, second server, restart and replaced certificate, keyboard-only) | [T-043](T-043-onboarding-ui.md) | part | open | open | – |
| Real credential provider, create and reopen a profile, pair a second installation, recover from a locked provider | [T-133](T-133-linux-profile-vault.md) | – | – | pass | – |
| Run the [installed checklist](../../testing-app.md#qualify-the-installed-linux-packages) with a clean deb install, including locked keyring recovery and transfer in both directions | [T-134](T-134-linux-profile-recovery.md) | – | – | open | second OS open |
| Repeat the [installed checklist](../../testing-app.md#qualify-the-installed-linux-packages) with AppImage, including locked keyring recovery and transfer in both directions | [T-134](T-134-linux-profile-recovery.md) | – | – | open | second OS open |
| [Open and paste invitations](../../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation) in Discord and Steam, cold and running. Check both schemes, clipboard denial, pairing, preferred startup and a live call with a draft. Windows first. | [T-203](T-203-invitation-links.md) | open | open | open | chat clients open |
| [Server verification](../../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation) at both sizes. Test self-signed invitation, address only, verified domain, cancellation, changed identity and unaided arrival on Welcome. | [T-204](T-204-server-verification.md) | open | open | open | guest open |
| [First profile and username](../../alpha-test-checklist.md#first-profile-and-username) at both sizes. Check name visibility, retry and recovery with an unaided guest. Count actions through Welcome and the first peer-confirmed message. | [T-205](T-205-first-profile.md) | open | open | open | guest open |
| [First headset check](../../alpha-test-checklist.md#first-headset-check) on a Windows gaming PC first. Verify default and USB devices, permission refusal, unplug and retry. Confirm a two-way call separately. | [T-206](T-206-first-voice.md) | open | open | open | listener open |
| [Install from an invitation](../../alpha-test-checklist.md#install-from-an-invitation) on clean Windows x64 first, then Apple silicon. Test both routes, retries, unavailable builds and expiry. Check request privacy, previews, logs and invitation use. Time installation and the first message separately. | [T-207](T-207-download-to-join.md) | open | open | – | reviewed release, website and guest open |
| [Connection help](../../alpha-test-checklist.md#connection-help-and-problem-reports) on Windows x64. Have a guest explain a stopped connection, preview and copy the summary, then retry through Welcome with the same profile. Repeat with saved and automatic connections. | [T-208](T-208-connection-troubleshooting.md) | – | open | – | guest and host open |
| [Problem report](../../alpha-test-checklist.md#connection-help-and-problem-reports) during game sharing on Windows first, then Apple silicon. Check both entry points, an offline report, opt-in note, clipboard, native save and the extracted ZIP. | [T-209](T-209-report-a-problem.md) | open | open | – | sharing peer open |
| [INV1–INV7](../../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation) at both sizes. Verify a whole invitation, restore, Welcome focus and access, first peer-confirmed message and backup handoff. Record the two action counts separately. | [T-192](T-192-invitation-first.md) | part | open | open | peer open |
| [START1–START4](../../alpha-test-checklist.md#preferred-server-on-launch) at both sizes. Quit and relaunch with and without an opt-in. Check a paired computer, cancellation, changed trust, locked keys and a removed target. | [T-193](T-193-preferred-server.md) | part | open | open | paired device open |
| Keyboard-only join and recovery at both reference sizes, approved frames, chat before microphone setup | [T-143](T-143-onboarding-transitions.md) | open | open | open | – |
| 50×30 fixture scrolls smoothly; moderator moves and reconnect in installed builds; restricted account's disabled actions | [T-044](T-044-channel-voice-ui.md) | open | open | open | – |
| PTT release, focus loss, mute and deafen silence transmission | [T-044](T-044-channel-voice-ui.md) | open | open | open | – |
| 10k cached messages scroll at 60 fps on a mid laptop | [T-045](T-045-text-chat-ui.md), [T-045B](T-045B-rich-chat-composer.md) | open | open | open | – |
| Installed-app keyboard navigation and native link opening | [T-045B](T-045B-rich-chat-composer.md) | open | open | open | – |
| File picker and drag/drop uploads, clipboard files, `Downloads/Sideband downloads`, audio/video playback | [T-045C](T-045C-chat-attachments.md) | open | open | open | – |
| In chat and DMs check the media switch, screen reader names, poster, inline and fullscreen playback for MP4 and WebM, unsupported codecs, a cancelled download, Open, Show in folder and platform download marks. | [T-161](T-161-chat-media.md) | open | open | open | – |
| On a disposable upgraded server dismiss the one-time prompt and reconnect. Verify Forever, then change the period while a second member has a file staged. Check the native time-unit picker and screen reader announcement when an old upload expires. | [T-162](T-162-upload-retention.md) | open | open | open | – |
| On a test server use two installed clients. Revoke channel access during review, then clean up test files by date with private uploads included. Verify anonymous totals, keyboard focus, playback and download cancellation, and the retained filename after reconnect. | [T-163](T-163-upload-storage.md) | open | open | open | – |
| In a new message, a reply and an edit, type with a native input method and spell check around custom emoji. Check keyboard selection, undo, screen reader names, reduced motion and restoration at 760 × 600 and desktop width. | [T-164](T-164-inline-composer-emoji.md#verification) | open | open | open | – |
| Use two installed clients. Apply and lift a timeout during an emoji reply, reconnect, and try slow mode in text and voice-room chat. Check private reasons, existing DMs, keyboard focus and the screen reader announcement at expiry. | [T-165](T-165-text-moderation.md#verification) | open | open | open | – |
| Notifications from the background (mention, DM, click-through, badges), then DND, server mute, channel levels, reconnect, revoked access, multiple servers | [T-055](T-055-notifications-sounds.md) | open | open | open | – |
| Hear all ten [Wood sounds](T-156-sound-design.md) and [previews](T-155-notification-sounds.md) in and out of voice. Check disabled switches, DM alerts from a second server, selected output, zero volume, deafen, lost/restored and onset under 50 ms | [T-055](T-055-notifications-sounds.md) | open | open | open | – |
| Chat, rings, level meter and notifications still update with no ACL denial; window size and position survive restart; packaged build has no event inspector | [T-095](T-095-desktop-shell-hardening.md) | open | open | open | – |
| Dropping a file on the composer attaches it; middle-clicking a link opens no window | [T-095](T-095-desktop-shell-hardening.md) | – | open | – | – |
| Jump to an old reply, load through the gap and return to latest without marking intervening messages read | [T-096](T-096-chat-history-notices-redaction.md) | open | open | open | – |
| Kick and ban reasons appear on the server home. A refused voice rejoin shows a notice | [T-096](T-096-chat-history-notices-redaction.md) | open | open | open | – |
| Export report notes containing an `ss://` link and a host name and verify both are redacted | [T-096](T-096-chat-history-notices-redaction.md) | open | open | open | – |
| More than 100 DMs: scrolling the DM list loads the older ones; a resync over its page budget while reading older chat lands on the oldest kept message, at the newest when at the bottom | [T-108](T-108-desktop-followups.md) | open | open | open | – |
| A received `.command` and a zipped `.app` show the Gatekeeper prompt when opened; a `.bat` and an `.exe` from a received `.zip` show SmartScreen or the "downloaded from the internet" warning | [T-104](T-104-download-provenance-marks.md) | open | open | – | – |
| Fresh install of a labelled test build; downloaded-artifact Gatekeeper result; AppImage on older distributions | [T-075](T-075-installable-test-builds.md) | open | open | open | – |
| Guided test run and evidence export without a terminal, with a second participant (focus, device, sleep, reconnect) | [T-076](T-076-guided-voice-testing.md) | part | open | open | – |

## Screen share

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| Interactive source picker; 1080p30 with encode under 15 ms and under 25 % of a core (macOS needs a Mac that accepts 1080p sessions) | [T-071](T-071-screen-capture-encode.md) | open | open | X11, Wayland open | – |
| Keyframe request yields an IDR within 100 ms on hardware | [T-071](T-071-screen-capture-encode.md) | open | open | open | – |
| Watch two live shares. Check grid, focus, fullscreen and Escape, switching and moving the mini player by pointer and keyboard, pop-out and return. Verify one subscription per track, independent stop, recovery and immediate removal on leave or permission loss. | [T-159](T-159-in-room-viewer.md) | open | open | open | – |
| Compare room and separate window at matched physical resolution. Record CPU, GPU pass tails, missed deadlines, live latency and A/V skew. Check overlapping menus, dialogs, toasts, display moves, zoom, screen readers and surface recovery. Exercise X11 and Wayland separately. | [T-159](T-159-in-room-viewer.md) | open | open | open | – |
| Installed decoder backend and window controls; two viewer windows; recovery from decoder or network loss | [T-072](T-072-stream-viewer.md) | open | open | open | – |
| A/V skew within ±60 ms; latency under 150 ms on a LAN, under 300 ms through the VPS | [T-072](T-072-stream-viewer.md) | open | open | open | VPS |
| Grant and deny capture permission. Check [picker](T-157-share-picker.md) names, icons, preview refresh, own-window exclusion, keyboard, screen reader and the single Wayland portal. Share a display and a window, watch from another computer, reopen, cancel, stop, leave or switch voice | [T-073](T-073-screen-share-ui.md) | open | part | open | – |
| Desktop viewer window, one of two viewers on a shaped link (600 kb/s, 2 % loss): low rendition within 3 s, no visible gap or stale frame at either switch, overlay shows low then full; the other viewer unaffected | [T-074](T-074-adaptive-bitrate.md) | open | open | open | – |
| [One encoder, two viewers](../notes/streaming-verification.md#installed-checks-still-required). Limit one viewer to 600 kb/s with 2% loss. Measure stalls and recovery while the healthy viewer keeps full quality. Limit both and verify that the shared bitrate falls, then recovers gradually. | [T-074](T-074-adaptive-bitrate.md) | open | open | open | two viewers |
| Second hardware encoder session opens, and full-motion 1080p30 keeps 30 fps with both renditions encoding; or the share status shows "one rendition" and the call goes on | [T-074](T-074-adaptive-bitrate.md) | pass | open | open | – |
| Two machines through the VPS, one viewer on a weak network: switch, recovery and the other viewer's 30 fps hold; a healthy viewer on Wi-Fi stays on the full rendition; server upload per viewer matches `docs/self-hosting.md` | [T-074](T-074-adaptive-bitrate.md) | open | open | open | VPS |
| [Pause a share](T-199-share-privacy.md) in a Windows game first. With two viewers, verify no frozen picture, buffered audio or new capture. Repeat across viewer surfaces with another share and room voice running. | [T-199](T-199-share-privacy.md) | open | open | open | two viewers |
| Switch window → display → window without another Watch. Cancel, minimize, close or replace the source and race Resume with Stop, access removal and disconnect. Check keyboard conflicts and document platform limits. | [T-199](T-199-share-privacy.md) | open | open | open | two viewers |
| [Watch three shares](T-200-multi-stream.md#installed-verification) with voice, starting on a Windows gaming PC. Compare bytes, frames and voice stability in Grid, Focus, thumbnails and hidden players. Check native clicks, keyboard, pause, mixes and independent pop-outs. | [T-200](T-200-multi-stream.md) | open | open | open | three publishers and two viewers |
| [Window sound isolation](T-196-screen-share-audio.md#checking-windows-window-audio) on Windows. Verify owner and child audio, unrelated apps and Sideband excluded, silence, stop, window closure and restart. Repeat in an installed game session. | [T-196](T-196-screen-share-audio.md) | – | open | – | local and two clients |
| [Display sound isolation](T-196-screen-share-audio.md#checking-display-audio) with two external tones. Exclude the capturing app and a child that starts while sharing. | [T-196](T-196-screen-share-audio.md) | pass | open | – | local, no microphone |
| Prioritize a Windows gaming PC. While sharing a full screen, the viewer hears game audio and another app. Check voice, notifications and media from Sideband stay out, including on device change. Stop sound must keep video and voice live. | [T-196](T-196-screen-share-audio.md) | open | open | – | two clients |
| Measure flash-to-sound skew within ±60 ms. Verify independent viewer volume, mute, deafen, speech reduction, moving the player and reconnecting without stale sound. | [T-198](T-198-stream-playback.md) | open | open | open | two viewers |
| [Switch live quality](T-197-share-quality.md#remaining-live-check) between 1080p60 and supported 1440p presets on a moving game and a static desktop. Keep one viewer on Data saver and compare Auto with Prefer full quality on a slowed connection. Record FPS, drops, CPU, GPU, latency and voice continuity. Repeat with app audio when available. | [T-197](T-197-share-quality.md) | open | open | X11, Wayland open | two viewers |

## Server, VPS and load

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| 200 sessions: DM rename, then 50 role moves (read-pool wait, CPU); 4,000 group DMs Hello time; slow write plus chat burst, `sideband_slow_disconnects` 0 | [T-091](T-091-dm-welcome-fanout-limits.md) | – | – | – | VPS open |
| Load validation (2 h soak, 100 users with `perf`, worker threads, storms, UDP buffer errors, RSS); includes T-094's datagram latency rerun | [T-069](T-069-vps-load-validation.md) | – | – | – | VPS open |
| Backup and restore with ownership recorded; renewal hook with a real certificate; `nginx -t` with `limit_req_zone` and `upstream` | [T-098](T-098-deploy-ci-hygiene.md) | – | – | – | VPS open |
| Grafana/Prometheus dashboard imported into a running deployment | [T-063](T-063-diagnostics.md) | – | – | – | VPS open |
| Someone unfamiliar with the project follows `docs/self-hosting.md` on a fresh VPS and connects a desktop client (note who and when) | [T-064](T-064-documentation.md) | – | – | – | VPS open |
| Fresh systemd install on the `init` defaults: the desktop, given only the host name, logs in and loads history; then `tls-alpn-01` against Let's Encrypt staging issues a certificate with `bind_http` on 443 | [T-115](T-115-default-ports-agree.md) | – | – | – | VPS open |
| One hour per fuzz target; second-person review of `docs/security.md`; MPL-2.0 exception decision | [T-067](T-067-security-acceptance.md) | – | – | – | open |

## Release and GitHub (maintainer)

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| Regenerate `pnpm-lock.yaml` with the pinned Node and pnpm; `pnpm install --frozen-lockfile` and `pnpm check` leave git clean | [T-098](T-098-deploy-ci-hygiene.md), [T-095](T-095-desktop-shell-hardening.md) | open | – | – | – |
| Dispatch `ci.yml` (first Linux run of the feature steps and Compose smoke, first `windows-2025`) and `public-repo.yml` with Gitleaks | [T-098](T-098-deploy-ci-hygiene.md) | – | – | – | GitHub open |
| Dispatch `ci.yml`: the uncompiled Windows Mark of the Web code builds and `saved_downloads_carry_the_mark_of_the_web` passes | [T-104](T-104-download-provenance-marks.md) | – | open | – | GitHub |
| Dispatch `fuzz.yml` with every target | [T-101](T-101-router-tolerance-parser-fuzzing.md), [T-067](T-067-security-acceptance.md) | – | – | – | GitHub open |
| Dispatch `ci.yml` and verify that `cargo deny` passes without the SQLite advisory exception | [T-110](T-110-ci-release-followups.md) | – | – | – | GitHub open |
| Dispatch `ci.yml`: the Linux job installs `libdbus-1-dev` and builds `ss-audio` with `audio_thread_priority/with_dbus`; container smoke and reconnect chaos still build | [T-117](T-117-linux-realtime-audio.md) | – | – | – | GitHub open |
| Dispatch `fuzz.yml`: all seven targets on `ubuntu-24.04`, locked fetch passes, `fuzz/Cargo.lock` unchanged; Dependabot accepts `/.github/buildkit` | [T-110](T-110-ci-release-followups.md) | – | – | – | GitHub open |
| Environments `desktop-release`, `desktop-signing`, `server-release` with secrets moved in; rulesets for `main` and `server-v*` | [T-097](T-097-release-pipeline-gating.md) | – | – | – | GitHub open |
| Desktop release from a non-main branch fails; `server-v0.1.0` dry run, re-dispatch without `force` fails; first update-enabled release with no signing variables in the log and `gh attestation verify` | [T-097](T-097-release-pipeline-gating.md) | – | – | – | GitHub open |
| Signing credentials provisioned; fresh install and N→N+1 updater upgrade of every package | [T-057](T-057-packaging-updater.md) | open | open | open | GitHub |
| Developer ID notarization `Accepted`; `spctl` and `stapler validate` pass on the DMG; Input Monitoring survives an update | [T-057](T-057-packaging-updater.md), [T-097](T-097-release-pipeline-gating.md) | open | – | – | – |
| Update-enabled release dispatch with `WINDOWS_CERTIFICATE`: `windows-signing` passes, its in-job `signtool verify /pa` passes on both installers and the MSI's executable, and its log shows no `pnpm`, `cargo build` or `tauri build` | [T-111](T-111-windows-signing-job.md) | – | – | – | GitHub open |
| `signtool verify /pa` on the installed `sideband-desktop.exe` and `uninstall.exe` (NSIS) and on both downloaded installers | [T-111](T-111-windows-signing-job.md) | – | open | – | – |

## Custom emoji, emoji picker and reactions

Merged on 2026-12-11 (#78, #99, #79). A real-app pass on macOS that day
covered the commands, images under the content security policy, an upload
with a rotated JPEG, live updates, the refusal toast and both remove dialogs;
it sent no real input to the window, so the rows below are still owed.

The maintainer ran the macOS rows by hand on 2026-12-11 on a debug build of
`957e596` (macOS 27). Of the last row, only the bot check was run by hand.

Dropped on 2026-12-12 by the maintainer's decision: two devices of one account
(the server test of the image transfer allowance is enough), an older desktop
build against a new server (no compatibility checks until a proper release;
the project is in alpha), and reacting in a group DM by hand (T-130 adds a
server test).

| Check | Task | macOS | Windows | Linux | Server / other |
|---|---|---|---|---|---|
| Select a message with a custom emoji, copy with the keyboard and paste elsewhere: `:name:` in place of the image, line breaks kept; the message menu's Copy gives the same | [T-124](T-124-emoji-in-chat.md) | pass | open | open | – |
| Reduce motion on in the operating system: animated emoji stop in chat, the picker, the Manage emoji page and reaction counters without a restart | [T-121](T-121-desktop-emoji-sync-and-cache.md), [T-124](T-124-emoji-in-chat.md) | pass | open | open | – |
| Screen reader: inline emoji, the `:` suggestions, the picker grid, the Manage emoji page, reaction counters, who reacted and the toast are all named and reachable | [T-124](T-124-emoji-in-chat.md), [T-125](T-125-emoji-picker.md), [T-126](T-126-manage-emoji-page.md), [T-127](T-127-reactions-desktop.md) | pass | open | open | – |
| Keyboard only: tab into a reaction row, move with the arrow keys, open who reacted, Escape, and focus returns as the Interaction plan says | [T-127](T-127-reactions-desktop.md) | pass | open | open | – |
| Add emoji through the native file dialog: a photo with a rotation tag previews upright, and the crop, the preview and the uploaded emoji look the same | [T-125](T-125-emoji-picker.md) | pass | open | open | – |
| Select Light in Display. Check the reaction toast, Who reacted and both Remove emoji dialogs in the picker and Manage emoji. See the [browser check](T-153-display-settings.md#verification). | [T-127](T-127-reactions-desktop.md), [T-126](T-126-manage-emoji-page.md) | open | open | open | pass (Chromium) |
| After the fixes of 2026-12-11: no notification permission error on page load; a bot created with `ss-server bot create` on a running server is not shown as "(left …)"; a history load refused for rate shows a sentence | [T-129](T-129-real-app-pass-fixes.md) | part | – | – | – |

## Maintainer decisions and reviews

Not hands-on tests, but they keep tasks open:

| Item | Task |
|---|---|
| Review of this reconciliation (plan documents, statuses, this page) | [T-099](T-099-plan-doc-reconciliation.md) |
| Second-person review of `docs/security.md` | [T-067](T-067-security-acceptance.md) |
| Decide Linux desktop release defaults after both package checks | [T-134](T-134-linux-profile-recovery.md) |
| Invitation-first chosen on 16 December. Run the [first-time guest trial](../notes/invitation-trial.md#how-to-run-the-comparison) on the revised routes and record completion, trust, voice and backup results. | [T-144](T-144-invitation-first-trial.md) |
