# Dependency maintenance

The Rust and desktop package review was on 2026-12-18. The workflow and
toolchain review was on 2026-11-11 (T-098 and T-110).

CI and releases remain manual. Changes to Rust build inputs on `main`
refresh the [Windows test cache](testing-app.md#shared-windows-test-cache).
Review Dependabot proposals for compatibility and run the relevant checks
before merging.

## Alpha dependency review, 2026-12-18

The review covered 117 direct Rust crates in the product workspace and 33
direct desktop packages. The lockfiles updated 25 and 14 respectively.
`cargo update --dry-run --verbose` proposed only transitive changes after
the refresh. The release audit and `pnpm audit` passed. The fuzz and LiveKit
workspaces passed their separate advisory checks.

| Remaining update | What to verify before adopting it |
| --- | --- |
| `quinn-udp` | Preserve Quinn's UDP backend. Retest transport. |
| `windows`, `windows-core`, `windows-version`, `audio_thread_priority`, `signal-hook` and `wgpu` | Check native bindings, audio scheduling and rendering on their target systems. |
| `bip39` and `moxcms` | Review incompatible releases against profile recovery and upload validation tests. |
| TypeScript 7.1.2 and pnpm | Respect the release-age cutoff. Change pnpm together with the CI and local toolchain pins. |

On 2026-12-27 `metrics`, `metrics-exporter-prometheus`, `miniz_oxide`, `rfd`
and `tokio-tungstenite` moved to their next incompatible releases. `metrics` and its exporter must move together: with two copies of
`metrics`, the exporter installs its recorder in one and the server's counters
go to the other. `notify` moved to 9 the same day. It pulls in `xxhash-rust`,
so `deny.toml` allows that crate's BSL-1.0 licence.

On 2026-12-29 `zbus` moved to 5.19.2 and 6.11 on the Linux desktop. Older ones let
another local program cut Sideband off from D-Bus or use up its memory
(RUSTSEC-2026-0724, 0740 and 0741). Both versions stay until the Tauri plugins and
`moq-video` move to `zbus` 6.

Tauri moved to 2.13 on the same day. Its Rust crates, `@tauri-apps/api` and
`@tauri-apps/cli` share a minor version. On Linux, `gtk`, `gdkx11-sys` and
`gdkwayland-sys` in `apps/desktop/src-tauri/Cargo.toml` must match the versions
that Tauri uses, so move them together. Verify window state, the tray, file
dialogs, screen sharing and packaging after each such update.

`windows` stays on 0.62 while Tauri 2.13 uses it: the app passes Tauri's window
handles to Windows calls, and the two versions have different types. `wgpu` stays
on 30 for the same reason: `moq-video` 0.22 takes the app's graphics device.
Dependabot skips newer versions of both. When Tauri or `moq-video` moves, remove
the matching rule in `.github/dependabot.yml` and move them together.

On 2026-12-31 `jiff` moved to 1.1 (when daily and weekly rounds of apps start),
`quick-xml` to 0.43 (feed previews) and `mach2` to 0.8 (a macOS example only).

`rten` runs the two models that read screenshots in apps (`crates/ss-reader`). Its
tests read real pictures, so they show whether an update still reads them.

`hang`, `moq-net` and `moq-video` moved to 0.22 on 2026-12-28. Their public types
come from each other, so move them together. `moq-video` ends a capture when its
source changes size, and its encoders refuse a picture in another color space.
`crates/ss-video` reopens each of them. It also declares the picture order in
H.264 parameter sets, since VideoToolbox otherwise shows pictures several frames
late. After an update, resize a shared window, and share between Windows and
macOS in both directions.

## Toolchains and Actions

- Rust stable is pinned in `rust-toolchain.toml` and aligned with workflow inputs.
- Desktop development uses Node 26.13.0 and pnpm 12.18.0. The desktop package
  records its Node engine and package-manager version; CI uses matching versions.
  `scripts/check-desktop-toolchain.mjs` (run by `just check-desktop` and the
  frontend workflow) fails when either differs. Prettier ignores
  `pnpm-lock.yaml`: the lockfile is committed exactly as pnpm 12.18.0 writes it.
- GitHub Actions use immutable commit SHAs, annotated with their release versions.
  Resolve updated SHAs from each official action repository, and review migration
  notes before changing major versions.
- Apple Silicon builds use `macos-15`; optional Intel builds use `macos-15-intel`.
  The retired macOS 14 runners cannot build new releases.
- Runner images are pinned: `ubuntu-24.04` (and `ubuntu-24.04-arm` for the aarch64
  server), `macos-15`, `windows-2025`. Move a label deliberately, not through a
  `*-latest` alias. Dependabot does not update runner labels.
- Dependabot covers the actions (by commit, including `dtolnay/rust-toolchain`,
  whose `v1` tag every workflow pins), the Docker base images in `deploy/`, the
  BuildKit image of the server release (`.github/buildkit/Dockerfile`, read by
  `release-server.yml`), and both Cargo lockfiles. It does not cover the Rust
  version, the fuzzing nightly, or the tools `taiki-e/install-action` installs
  (`cargo-deny`, `cargo-fuzz`: newest at run time). `fuzz/Cargo.lock` is
  refreshed from the workspace lockfile; see `fuzz/README.md`.

## Frontend compatibility

TypeScript 7 compiles the app. `typescript-eslint` still requires the TypeScript 6
JavaScript API, so the package follows Microsoft's supported alias arrangement:
`@typescript/native` resolves to TypeScript 7 and `typescript` resolves to
`@typescript/typescript6`. Remove the compatibility alias only when lint tooling
supports the new API. See [TypeScript's migration guidance](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/#running-side-by-side-with-typescript-6-0).

Vite 8 uses Oxc minification. The Safari 16 target covers WebKit on macOS and Linux
and supports the BigInt permission masks; Windows targets Chrome 105.

Keep pnpm's release-age protection. Check changes to `pnpm-workspace.yaml`
after an update because pnpm can add exceptions automatically. The lint
packages now accept patched minimatch releases without an override.
Check the TypeScript aliases with `pnpm view typescript version` and
`pnpm view @typescript/typescript6 version` as `pnpm outdated` can miss them.
On 2026-12-18, TypeScript 7.1.2 satisfied the lint parser's optional native
peer but was inside the 24-hour waiting period. Recheck with `pnpm peers check`
after updating the alias.

Keep the Tauri API and CLI on the same minor as the Rust runtime. Tauri 2.13
needs the 0.19 GTK and GDK bindings. Upgrade those together with the Linux
Wayland and X11 bindings and test native views on both window systems.

## Rust compatibility and checks

Direct dependencies and Cargo.lock were reviewed against crates.io stable
releases, including major updates. Keep pre-release TLS versions out until the
QUIC stack supports them. `quinn-udp` stays on 0.5 to match Quinn 0.11: its
macOS batching feature must apply to the actual transport dependency, rather
than an unused parallel 0.6 copy. Dependabot skips 0.6 and later for that reason.
Remove the rule in `.github/dependabot.yml` when Quinn moves, then check with
`cargo tree --locked --target aarch64-apple-darwin -i quinn-udp -e features` that
Quinn and `ss-net` share one copy with `fast-apple-datapath`. The reqwest and ACME features retain the
ring TLS provider. `ss_net::tls::crypto_provider` makes the same selection for
QUIC and HTTPS. [Rustls 0.23.48](https://github.com/rustls/rustls/releases/tag/v%2F0.23.48)
deprecated ring because it lacks post-quantum support. Revisit the provider
when a replacement can support the static musl builds and Quinn together.

`cargo deny --locked check` checks every workspace feature, including VA-API
and NVENC. The only exception covers the chrono maintenance notice
([security guide](security.md#11-dependencies)). Refresh the [fuzz lockfile](../fuzz/README.md)
from the workspace after a change. Check standalone lockfiles separately from
the repository root.

```sh
cargo deny --manifest-path fuzz/Cargo.toml --config deny.toml --locked check advisories
cargo deny --manifest-path experiments/livekit-spike/Cargo.toml --config deny.toml --locked check advisories
```

Before publishing a dependency refresh, run frontend checks and production build,
workspace tests and strict Clippy, packaging-script tests, `pnpm audit` in
`apps/desktop` and `cargo deny --locked check`. Build the selected release
platforms to catch native API differences.

### Real-time audio on Linux

Added 2026-11-16 (T-117). `ss-audio` enables
`audio_thread_priority/with_dbus` on Linux only, so the voice threads ask
rtkit for real-time priority over the system D-Bus. That adds `dbus` 0.6.5
(MIT OR Apache-2.0) and links the system `libdbus-1` through `libdbus-sys`
0.2.7 (MIT OR Apache-2.0; already used by tao). The build needs
`libdbus-1-dev`, which `install-linux-deps.sh` installs for the `desktop`
and `audio` sets. `audio_thread_priority` 0.35 requires `dbus` 0.6, so it
sits beside tao's 0.9 until upstream moves; `cargo deny` reports this as a
duplicate warning. `signal-hook` 0.3 (MIT OR Apache-2.0, already in the
lockfile through crossterm) catches the `SIGXCPU` that rtkit's
`RLIMIT_RTTIME` soft limit would otherwise make fatal. macOS and Windows
builds do not change.

## CI runner time

CI and releases start by hand. Only the two cache workflows on `main` start
by themselves. After validating the build inputs, releases start preflight,
platform checks and packaging together. Publication requires all of them. The
[fast Windows ZIP](testing-app.md#fast-windows-test-build) runs independently
with focused checks and its own Rust cache.

The browser tests are split over four runners, because one after another they
take over ten minutes. [`shard.mjs`](../apps/desktop/e2e/shard.mjs) gives each
runner every fourth test.

Windows runs the optional media checks alongside workspace tests on a second
runner. Linux and macOS run the same media checks in their workspace jobs.

Tests that run again with native credentials or ten times on Windows select
the whole workspace and filter by name. That reuses the test programs already
built. Selecting one package would build its dependencies again.

The general CI job runs workspace tests/lints once (which already include the
desktop crate), rather than repeating them through `just check-desktop`. Formatting
runs only on Linux. Audio feature combinations, input integration, container smoke,
and reconnect chaos coverage remain. Select the `benchmarks` input when performance
measurements are needed; these otherwise add separate release-profile builds.

Installer archives upload without redundant compression and temporary build
artifacts expire after seven days; published release assets are unaffected.

### Shared Rust caches

A branch can restore a cache saved on `main`, but not one saved on another
branch. [Rust cache](../.github/workflows/rust-cache.yml) therefore builds the
dependencies on `main` for Linux, macOS and Windows, and platform checks only
restore them. It runs when the Rust manifests, lockfile, toolchain or Cargo
configuration change, and on Mondays and Thursdays because GitHub deletes a
cache nobody restored for seven days. An exact match ends the job early. It
compiles the tests without running them, and a failed build saves nothing.

GitHub keeps 10 GB of caches per repository and deletes the least recently
used ones first. To stay below that:

- Only `main` saves Rust caches. A branch that changes `Cargo.lock` restores
  the closest cache from `main` and builds the difference on every run.
- Both Windows jobs share one cache.
- Container smoke and reconnect chaos have none. They finish before the
  platform jobs either way.
- CI builds without debug info. Panic messages still name the file and line,
  but a backtrace does not. Set `CARGO_PROFILE_DEV_DEBUG` locally for that.
- Release and test packages have none, so shipped binaries are compiled from
  source. The [Windows test ZIP](testing-app.md#shared-windows-test-cache)
  keeps its own.

The cache name covers the Rust version, every installed toolchain and all
`CARGO_*` variables. Both workflows must set the same values before the cache
step, or CI finds nothing; `scripts/ci-scope.test.mjs` compares them. Nightly
rustfmt is installed after that step because it changes every day. When you
change what the cache workflow compiles, rename `shared-key` in both files.
Otherwise the old cache still counts as an exact match.

Look for `Restored from cache key` in the `Swatinem/rust-cache` step. To fill
a missing cache, run `gh workflow run rust-cache.yml --ref main`.

### Checks a branch cannot affect

Standalone CI compares the branch with `main` and leaves out the slow extra
checks that none of the changed files can affect: optional media checks,
reconnect chaos, container smoke and the ten repeats of session revocation on
Windows. The folders are listed in [`scripts/ci-scope.mjs`](../scripts/ci-scope.mjs).
A change to a Cargo manifest or lockfile, the toolchain, `.github/`, `scripts/`
or any path the list does not know runs everything. So does CI on `main`.

Skipped jobs and steps show as skipped, and the run summary names them. Run
everything with `gh workflow run ci.yml --ref <branch> -f full=true`. Selecting
`benchmarks` does the same. Releases always run every check.

On 27 December 2026, runs without a cache took about 33 minutes. With all
caches restored, one full run took 16.5 minutes and one run with every extra
check skipped took 13.9 minutes. The three caches used 5.7 GB.

### Timeouts and measuring

Linux setup uses `scripts/install-linux-deps.sh`: two network retries, 30-second
network timeouts, bounded package-lock waits, and separate update/install deadlines.
Every job sets `timeout-minutes` (a job that calls a reusable workflow gets the
called jobs' limits), so a stalled run does not consume the default six hours. A slow mirror now
fails explicitly instead of occupying a runner indefinitely; rerun only failed jobs
for transient infrastructure errors. Cold builds still take longer after dependency
or toolchain upgrades, and cache hits do not eliminate native linking or packaging.

Validate workflow edits with `actionlint` and `bash -n scripts/install-linux-deps.sh`.
Measure actual run durations before claiming a percentage improvement.
