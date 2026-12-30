# Sideband testing builds

**Use Windows or macOS for the installed voice tests.** Linux desktop builds
are experimental. Builds containing T-133 support creating a profile or
linking another computer with Secret Service. Older builds can still reject
profile creation. [T-134](https://github.com/tommyri/sideband/blob/main/docs/plan/tasks/T-134-linux-profile-recovery.md)
tracks backup file recovery and both package formats. Linux hosting is supported.

For the next Mac, Windows and VPS run, use the [desktop alpha test checklist](https://github.com/tommyri/sideband/blob/main/docs/alpha-test-checklist.md). It includes the expected results and a place to record findings for each alpha.

For downloadable versioned installers, use the manual
[desktop release workflow](desktop-releases.md). It supports OS selection and
replacement of an existing development version.

These are internal test builds, not stable releases. T-018's voice comparison
is still a release gate. On first launch, open or paste a private invitation.
Review the address and choose **Join server**. Check for **Matches your
invitation** or **Verified domain**. If the identity changes, stay
disconnected and contact your host. Name a profile or choose **I already have a
profile** to link a computer or restore a backup. Verify the username and
invite code, then choose **Join with profile**. From Welcome, choose a
channel and send a message. Check the backup offer on a new profile.

With [automatic connection](user-guide.md#choose-what-opens-on-launch)
enabled, quit and reopen Sideband. Verify the selected membership and
Welcome page before opening any channel. Check cancellation and recovery
using the [startup checklist](alpha-test-checklist.md#preferred-server-on-launch).

With manual startup, choose **Connect as** for a linked membership or
**Connect to server** for a saved session. If that session expired, use
profile sign-in. A refusal must preserve the saved choice. Use **Sign-in
options** or check with the host before removing anything. Follow the
[onboarding test](alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation).
Audio settings (T-051), global shortcuts (T-058), and guided reports (T-076)
are available.
The browser-only design preview still contains sample data.

How to add a server, talk, set up audio and push-to-talk, and use the
keyboard shortcuts is in the [user guide](user-guide.md). Sessions and server
order survive restarting the app. The native app-data directory contains
private JSON session and pin files. Profile keys live in the OS credential
store. Exclude these files and credentials from test reports. Actual gaming,
permission/revocation and compositor behavior still need the T-058 manual
matrix; device switching speed, permission flows and audible quality still
need real-machine validation.

## Live diagnostics

Open **Build → Diagnostics**, choose **Diagnostics** in Audio settings or
press **Ctrl+Shift+D**. The same window comes forward each time. Keep it
beside the main window as you switch conversations. The measurements follow
the voice connection first and then the selected server outside voice.
Closing the window stops polling. No microphone or shortcut permissions
are requested. The built-in deafen shortcut remains **Ctrl/Cmd+Shift+Alt+D**.

- **Overview** keeps up to 120 samples from the last minute. The client
  polls about every 500 ms. Missing or delayed samples leave gaps. Changing
  connections clears history. Record the build and commit on both computers.
- **Connection** shows round-trip time, path MTU, datagram ceiling,
  congestion window, UDP datagrams, byte totals and throughput. Each endpoint
  reports how many QUIC packets it sent and marked lost. Sideband asks the
  server at most once per second for your connection alone. A missing sample
  has no loss estimate. For an independent check, the operator can use
  `ss-server conn list --data-dir ./data` and the dashboard in `deploy/grafana/`.
- **Voice** shows the active codec, frame size, encoder bitrate, FEC, input
  level, global input, selected devices, sample rates, processing and buffer
  counters. For each speaker check jitter delay, missing and late frames and
  concealment. Software stage timings measure work per 10 ms frame. Use the
  calibrated guided test for mouth-to-ear latency.
- **Screen sharing** separates sending from watching. Sender FPS and
  bitrate are averages over the full-resolution stream. Check each viewer’s
  rendition, drops, decode errors and video minus mixed-audio time. This skew
  excludes hardware output latency. Compare the same track in the room and
  popped out. Check a second stream while switching between conversations.
- **Storage** measures file sizes in the background. Choose **Open folder**
  to inspect a location. Desktop settings use files and attachment previews
  stay in memory. **Logs** shows the last 64 categorized events since the app
  started. Copy logs copies the displayed lines.

Sideband also keeps a [history of the last 12 hours](#diagnostics-history)
while this window is closed. **Report a problem** includes it.

For a fault you just noticed, choose **Report a problem** here or in
**Help**. **How far back** starts on **Everything**, up to 12 hours, and shows
the times the report really covers. The text lists up to four of the latest
problems and recoveries. `diagnostics.log` has every event and reading in that
period, one JSON object per line. `report.json` has details, including screen
sharing, from the last minute that this window was open. Offline, the report
still covers the time before the connection was lost.
Opening the action again brings back the same draft. A report doesn’t
start a recording or interrupt a guided voice test.

Choose **Review report**. **Copy text** uses the short preview. **Save ZIP**
opens a file chooser. Under **ZIP contents** you can inspect `report.json`,
`diagnostics.log`, `schema.json` and `notes.txt`. Your note starts excluded.
Only **Include my note when copying or saving** adds it to the short
preview and `notes.txt`. Editing clears the choice. Check for private
details before sharing. Nothing is uploaded. See the
[installed trial](alpha-test-checklist.md#connection-help-and-problem-reports).

For the existing diagnostics-only export, **Preview report** freezes
the measurements while live sampling continues.
**Copy diagnostics** copies the preview. **Save log bundle** writes a local ZIP
with the T-076 report, schema, diagnostic events and an empty notes file.
The report excludes server names and addresses, paths, device identities,
messages, credentials, arbitrary log text and recordings. Review before
sharing. A report leaves listening outcomes unscored.

### Diagnostics history

`diagnostics-history.jsonl` in the log folder holds up to 2,000 events and one
reading every 10 seconds while a server is connected or reconnecting. Each
line is one JSON object:

- An `event` has a time and a fixed description, such as **Audio output
  failed: device not available** or **Microphone open; audio output open**. A
  start without **App closed** before it follows a crash or a power loss.
- A `reading` has the connection phase, round trip, packet and byte counters
  and, in voice, sample rates, bitrate, buffer counters and speaker totals. A
  sample rate is empty while that stream is not open.

New events are written as they happen. Lines older than 12 hours are removed
at startup and once an hour. If Sideband is not started again, the file stays.
On macOS and Linux only the owner's account can read it. On Windows it
inherits the access of the user's own folder. The history has no names,
addresses, device names, messages or operating system error text. Readings
make no server requests and nothing is uploaded.

**Audio and shortcut settings damaged, defaults in use** means that Sideband
could not use `audio.json`, or the older `shortcuts.json`, at startup. The
file stays in the data folder with `.damaged` in its name, for example
`audio.damaged.json`. **Audio and shortcut settings could not be read** means
that the file is unchanged and changes are refused until a restart can read
it. Only a damaged file shows **Audio settings and shortcuts were reset** in
the app, naming the part that went back to the defaults.

| System | Log folder |
|---|---|
| Windows | `%LOCALAPPDATA%\com.sideband.desktop\logs` |
| macOS | `~/Library/Logs/com.sideband.desktop` |
| Linux | `~/.local/share/com.sideband.desktop/logs` |

You can also open it from **Diagnostics → Storage → Logs → Open folder**.

For the installed performance check, repeat the same voice and screen sharing
sequence with Diagnostics closed, open and closed again. Record process CPU,
audio underruns, dropped frames, network conditions and what the listener
heard on each run. Keep each platform open in the
[acceptance matrix](plan/tasks/ACCEPTANCE.md) until the comparison is recorded.

## Build locally

Install the Rust toolchain pinned by rust-toolchain.toml, Node 26.13.0, pnpm 12.18.0,
and the normal Tauri native build prerequisites for your OS. On macOS use
Xcode Command Line Tools; Windows requires Visual Studio C++ build tools and
WebView2. Linux build packages are listed in `scripts/install-linux-deps.sh` under `desktop`.

From the repository:

```sh
cd apps/desktop
pnpm install --frozen-lockfile
cd ../..
node scripts/build-test-desktop.mjs
```

Defaults: native macOS app ZIP + DMG, Windows x64 NSIS/MSI installers, Linux x64
deb + AppImage. The app ZIP preserves macOS bundle permissions and symlinks.
For a quick local packaging check:

```sh
node scripts/build-test-desktop.mjs --debug --bundles app
```

The quick command is macOS-only. Debug builds are unsuitable for performance
acceptance; report their profile honestly. Optional macOS Intel packages use
`--target x86_64-apple-darwin` after installing that Rust target. Cross-OS
packaging is unsupported; use the CI matrix or the target machine.

Each invocation creates a new folder in target/test-builds containing packages,
build-info.json, INSTALL.md (this document), and SHA256SUMS. The identity
includes version, full commit, target, test channel, profile, local/CI origin,
and whether the source tree had changes, including untracked files. No source
paths or credentials are copied into the identity.

### Test Linux profiles

Run the desktop in a user session with D-Bus and a Secret Service provider
such as GNOME Keyring. Unlock the default keyring. If the provider is
missing or locked, start it or unlock it, then choose **Try again**.
If the key is missing, check the user account and keyring before retrying.
Sideband will not generate replacement keys for an existing descriptor.

For the integration tests, install `dbus`, `gnome-keyring`, `xvfb`, `xauth`
and `libglib2.0-bin` alongside the desktop build dependencies. Run
`bash scripts/test-linux-profile.sh` from the repository root. This uses
temporary homes and private buses. It covers create, reopen, device pairing,
reconnect, key removal and a locked keyring, including a later unlocked login.
It also cancels the native GTK open and save dialogs under Xvfb and restores
the macOS v1 and Linux v3 test files through the real credential store.

#### Qualify the installed Linux packages

Run the following separately for the deb and AppImage on clean Ubuntu
24.04 x64 desktops. Use a test server, disposable user accounts and a
second installation. Keep backup files and recovery words separate.

1. Record build ID, package checksum, desktop session and provider version.
   Install and launch the package. Record startup or missing library failures
   separately from keyring or server failures.
2. Unlock the default keyring. Create a profile, join by invitation and send
   a recognizable test message. Record the test member ID and roles on the
   server. Quit, restart, reconnect and confirm the same member and history.
3. Cancel **Save a backup**. Verify no file appeared. Save to a new file,
   keep the words privately and verify an existing file cannot be replaced.
4. On the fresh installation cancel **Restore from backup** at the file
   chooser. Try a damaged copy and incorrect words. Check that setup remains
   available. Restore the original with the correct words, reconnect and
   check the same member ID, roles, message history and ability to send.
5. Repeat the transfer both from Linux to macOS or Windows and back to a
   clean Linux account. Lock the keyring before reopening the profile,
   verify the recovery message, unlock and retry. Confirm the identity
   survives. Remove temporary accounts and files after the run.

Enter outcomes in [T-134](plan/tasks/T-134-linux-profile-recovery.md) and
the [acceptance matrix](plan/tasks/ACCEPTANCE.md). Never attach a backup,
key, recovery words or invitation.

### Test profile recovery and pairing on Mac and Windows

The desktop test suite restores the same synthetic backup fixture on either
platform. To exercise the OS credential store as well, run this from a local
checkout in a signed-in desktop session:

```sh
cargo test -p sideband-desktop --lib restore_and_export_the_interoperability_fixture_with_system_credentials -- --ignored
cargo test -p sideband-desktop --lib two_desktop_installations_pair_and_enroll_as_the_same_server_member -- --ignored
```

The pairing check starts two isolated installations and a local HTTPS/QUIC relay. It verifies rejection, replacement, matching phrases and separate sessions with the same membership. The Mac and Windows CI jobs run it with their native credential stores.

The backup check uses temporary profile directories, restores the macOS v1
and Linux v3 fixtures, exports new backups and removes its temporary credentials. For a
hands-on check, save a backup on one computer, then choose **Restore from
backup** on a fresh installation on the other with the relay offline. Check
the server name and username before reconnecting.

## Download workflow artifacts

Open **Actions → Desktop test builds → Run workflow** and select a trusted
branch. Leave the fast Windows option unchecked for the usual installer
builds. Download the artifact for your OS from the run. Downloads expire
after seven days. Manual runs have no production signing credentials and
publish no release, image or update feed.

A successful build does not establish installed acceptance. Use the run records
and platform build identity when reporting Windows/Linux installation results.

### Fast Windows test build

For a playback fix, select **Fast Windows x64 test ZIP only**. You can also
run the workflow from a checkout of the trusted branch after pushing it.

```sh
gh workflow run test-desktop.yml --ref "$(git branch --show-current)" -f quick_windows=true
```

Confirm the run's commit matches `git rev-parse HEAD`. The single Windows
job runs the stream and diagnostics frontend tests, builds an optimized
test executable, and checks its architecture, build identity and checksum.
It skips the full test matrix, installer and updater. Use regular packages
when testing installation, signing or updates.

Download the ZIP from the run summary. For a friend without repository
access, send the unchanged ZIP privately and confirm the commit and
**executable** SHA-256 from the summary over a trusted channel. Share the
[tester instructions](windows-test.md), also in the ZIP as `README.md`.
The executable uses the same local data as the installed app. Back up the
profile and quit from the tray before switching builds. Use a server built
from the same revision for protocol or server changes.

### Shared Windows test cache

Run the fast build on your own branch as usual. GitHub looks for the
Rust dependencies on that branch, then on `main`. A cache created on a
sibling branch is [outside the search scope](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#restrictions-for-accessing-a-cache).
The test job always compiles the selected revision and verifies the new
executable. Only runs on `main` save the cache, and release jobs use none.

[Windows test cache](../.github/workflows/windows-test.yml) runs on
`main` when the Rust manifests, lockfile, toolchain, Cargo configuration
or Windows test build recipe change. It also runs Mondays and Thursdays
at 03:37 UTC to keep the gap below GitHub’s seven-day inactivity limit.
An exact Rust cache hit skips Node setup and compilation. A miss or
partial restore builds the same optimized target and saves dependencies
after success. Maintenance never uploads a ZIP or starts a release.

If a build takes longer than expected, check the `Swatinem/rust-cache`
step for the key and `full match: true`. To seed a missing cache manually,
run the fast build with `--ref main` and wait for the post-job cache save
to finish before starting a fresh branch. The ZIP appears before the save.

## Install and identify

Extract the downloaded workflow archive first. Check SHA256SUMS before
installation: `shasum -a 256 <file>` on macOS, `sha256sum <file>` on Linux,
or `Get-FileHash <file> -Algorithm SHA256` in PowerShell; compare the digest.
Only install artifacts from a build/source you trust.

| OS | Installation | Permissions and caveats |
|---|---|---|
| Windows x64 | Run the NSIS setup .exe or MSI; launch Sideband from Start. | Unsigned test installers may trigger SmartScreen. Follow your machine's approved installation policy. WebView2 is required; the installer may need network access to install it. |
| macOS 15+, Apple Silicon | Open the DMG and copy Sideband to Applications, or expand the app ZIP and move the app there. Quit an older copy first. | Test builds are ad-hoc signed, not notarized. Gatekeeper may require an explicit approval through System Settings → Privacy & Security. Do not disable Gatekeeper or reset TCC. |
| Linux x64, Ubuntu 24.04 or compatible (experimental) | For packaging tests, use `sudo apt install ./<package>.deb` or mark the AppImage executable and run it. | [Secret Service](#test-linux-profiles), PipeWire, ALSA, WebKitGTK 4.1 and tray libraries must be available. Backup file restore and both package formats still need qualification. |

The application identifier remains com.sideband.desktop across builds. Up to
alpha.10 it was com.socialspeak.desktop: the first start of a newer version
moves that data to the new folders, and macOS asks for the microphone, Input
Monitoring and screen recording permissions again. An older version doesn't
find the moved data, so don't go back to one.
Install only one version at a time. Test and future production builds share
application data; uninstalling the binary does not erase saved server/session
data. The window close button can hide to tray; choose Quit to stop the app.
Uninstall using Windows Settings → Apps, moving the macOS app to Trash, or
your Linux package manager (delete the AppImage for that format).

Open **Build → About this test build**, or the tray's **About this test build**,
to see the version/channel, full commit, target, profile and source state.
Include these details in every report. Ordinary developer builds that bypass
the packaging script explicitly report development/unknown provenance.

The macOS bundle declares microphone use and the audio-input entitlement.
Approve microphone or Input Monitoring only when testing the corresponding
feature. Ad-hoc signatures may need permissions granted again after a rebuild;
stable Developer ID signing and upgrade persistence remain T-057.

## Connecting and reporting

Real voice testing will need a reachable test server, its host/ports,
and a private invitation from a trusted host.
Keep credentials out of screenshots and reports. To verify voice, join the same room
from a second installed client and check that you can hear the other participant.

Open **Help** in the server rail and, under **Testing**, choose **Guided voice tests**. Select a checklist and **Start run**. The
available checks cover PTT/fullscreen/focus, devices/permission/recovery,
controlled listening trials and calibrated acoustic measurements. Connect and
configure audio first. Close the panel to exercise voice controls, system settings
and other apps; collection continues. Reopen it to enter outcomes and notes,
then **Finish run → Preview sanitized bundle → Export ZIP to Downloads**.
The path is shown in the app (`Downloads/Sideband reports`). Share the ZIP
only when you choose. No network upload is performed.

Each step defaults to **not-run**. Only the tester can mark pass or fail; automatic
statistics never establish hearing quality, game pass-through or recovery success.
Record failures and reproduction conditions, including approximate recovery time.
The initial server is retained as the event source across reconnects. Start a new
run when testing another server, preset or condition. New runs replace the in-memory
run; export first. Closing the app loses unexported evidence.

Runs stop after 30 minutes and retain the last 500 events, with dropped-event
counts, monotonic receipt offsets and UTC start/end timestamps. Event payloads
are capped at 4096 characters and statistics at 32 speakers with omission counts.
Webview suspension can delay delivery; timing is diagnostic, not real-time proof.
Statistics originate in the voice core at 500 ms cadence. RTT is smoothed QUIC
network round-trip, jitter delay is applied receiver buffering, processing latency
is a chain estimate, and ring/loss/PLC/over-budget counters are cumulative for the
current worker/track (they reset on reopen). RMS is linear mixed-output amplitude.
Local transmit indicators use the native 40 ms speaking observation; they do not
prove remote audibility. Negotiated device format/buffer sizes are currently
unavailable and explicitly labelled. Device backend selection is a request, not
confirmation of the actual opened route. Missing statistics carry a reason.

The ZIP contains `report.json`, the versioned `schema.json`, `diagnostics.log`
(allowlisted semantic events only), and `notes.txt`. Full T-075 build identity,
settings at start/end, settings changes, permission/device/connection events,
configured shortcut actions and human observations are included. Server addresses,
user IDs, credentials, chat contents and arbitrary keys are never collected.
Identifying device details are omitted by default. Common credential patterns,
URLs, email and IPv4 addresses are redacted from text; inspect the preview because
unlabelled secrets or identifying prose cannot be reliably recognized. Do not
paste messages, passwords, tokens or invites into notes.

Controlled trials record preset/condition IDs and per-listener quality, effort
and delay scores (1 worst, 5 best). IDs do not apply settings automatically: apply
the desired settings before each run. Use one report per listener/condition with
consistent passage, room/noise, devices and volume. T-018 still requires at least
three people and its independent group go/no-go.

The app does not record audio. Optional externally recorded WAV evidence (up to
10 MiB) requires an explicit participant-consent checkbox before attachment and
a separate **Include the consented WAV in this export** choice, off by default.
Revoking consent clears the attachment. Audio and WAV metadata can identify people
and are not redacted; inspect the original before including it. The native exporter
also enforces both choices. Export size is limited to 16 MiB.

For acoustic latency, use a two-channel recorder sharing one clock: channel A at
the sending microphone, channel B at the receiving output. First capture the same
impulse on both channels to calibrate channel skew. Record routing, distances,
sample rate and calibration. Send several impulses through the voice room, preserve
failures, and locate departure/arrival sample indices in the original waveform.
Enter rate, indices, skew and an evidence reference per trial; the report calculates
`(arrival - departure - skew) / sampleRate × 1000` ms and labels it human supplied,
not independently verified. Without complete calibrated evidence, mouth-to-ear
latency stays unmeasured. Do not substitute network RTT or device estimates.

## Adaptive screen-share quality (T-074)

A sharer now sends two versions of the stream: the full one (the quality
preset, for example 1080p30) and a low one (640×360, 15 fps, about
0.3 Mb/s). The server gives each viewer one of them. A viewer whose own
network falls behind moves to the low one, the other viewers keep full
quality, and the viewer moves back once its network recovers.

### What was measured

Measured 2026-11-16 on an M4 Pro MacBook Pro running macOS 27.0.1. The
server ran locally, and one of two viewers went through a network shaper:
30 s at 600 kb/s with 2 % loss and 40 ms extra delay. The full results,
with each run's figures, are in
[T-074's notes](plan/tasks/T-074-adaptive-bitrate.md#measurements).

| What | Target | Measured |
|---|---|---|
| Slow viewer shows the low stream | within 3 s | 1.0–1.2 s |
| Longest freeze after that | under 1 s | 0.3–0.4 s |
| Slow viewer back on full quality after the network recovers | within 30 s | 0.2–14 s |
| Healthy viewer during all of it | 30 fps, no skipped group | 29.4 fps or more, nothing skipped |
| Full-motion 1080p30 with both versions encoding | 30 fps | 29.1 fps or more |
| Sharer CPU with both versions | under 25 % of a core | about 4 % |
| Encode time per frame, both versions together | 15 ms (T-071) | 16–17.5 ms: **over target**, frame rate still held |
| Only one hardware encoder available | voice stays connected | passes; the slow viewer still had 9.4 s of gaps over 1 s in 30 s |
| Server upload per viewer | – | see [self-hosting](self-hosting.md#1-what-you-need) |

Not yet tested: the desktop viewer window on a really slow network,
Windows and Linux, and two machines through a VPS or over Wi-Fi.

### Test it in the app

You need three clients: one sharer and two viewers, one of them on a slow
network. macOS's Network Link Conditioner slows the whole Mac down, so the
slow viewer must be alone on a second Mac. The sharer and the healthy
viewer can share the first Mac as two installed clients.

1. **Server.** Use the test server, or run one from a checkout as in the
   [README](../README.md#quick-start). For a local server that other Macs
   reach, set `bind_quic` and `bind_http` to the first Mac's LAN address
   rather than `127.0.0.1`.
2. **Network shaping on the second Mac.** Install Network Link Conditioner
   (Apple's *Additional Tools for Xcode*) and add a custom profile:
   downlink 600 kb/s, 2 % downlink packet loss, 40 ms downlink delay.
   Leave it off for now.
3. **Share.** On the first Mac, share a screen at 1080p30. The share
   controls show a status line, for example `low rendition ready · 4.0 Mb/s`.
   If it says `one rendition (no second hardware encoder)`, note it: that
   machine only has the single-stream fallback.
4. **Watch.** Select **LIVE** in Channels on one viewer and **Watch** in
   Members on the other. Minimize a viewer, then select **Watching**.
   Check that the same window comes forward and the sharer still sees
   two viewers. The statistics line in the
   viewer window (**View → Show stream statistics**, Cmd+I) shows which
   version is on screen (`full` or `low`), the frame rate and `dropped`.
5. **Slow one viewer down.** Turn the profile on on the second Mac. Check:
   - the slow viewer's statistics line says `low` within about 3 s, with no
     blank or stuck picture at the switch;
   - the sharer's status line shows `1 on low rendition`;
   - the healthy viewer stays on `full` at about 30 FPS, and its `dropped`
     count does not climb.
6. **Recover.** After about 30 s, turn the profile off. The slow viewer
   should be back on `full` within 30 s, again without a visible gap.
7. **Full motion.** Share a game or a full-screen video and check the
   healthy viewer still shows about 30 FPS.

Write down for each step what you saw: times, frame rates, any gap or
frozen picture, and the sharer's status line. Results go in the T-074 rows
of the [acceptance matrix](plan/tasks/ACCEPTANCE.md).

### Rerun the measurements

The scripted runs live in [`experiments/livekit-spike`](../experiments/livekit-spike/README.md#t-074-scenarios)
and use the real server and T-074's code. From that folder:

```sh
CARGO_TARGET_DIR=../../target cargo build --release --no-default-features
BIN=../../target/release/livekit-spike ./run.sh /tmp/t074 t074-impair
python3 -I analyze_t074.py /tmp/t074/t074-impair
```

The other scenarios are `t074-impair-gop2`, `t074-fallback`, `t074-hard`,
`t074-pattern`, `t074-screen` and `t074-screen-single`; the harness README
says what each one does.

## Acceptance record

T-075 notes in docs/plan/tasks/T-075-installable-test-builds.md track local
package verification separately from manual install/launch acceptance and
hosted build results. Signed updater packaging is implemented in T-057;
[release setup](release.md), installed upgrades and OS-signing acceptance remain.
Stable voice-quality approval remains T-018.
