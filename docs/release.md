# Packaging, signed updates and server releases

CI and publication start manually. The Windows test dependency cache has
separate maintenance triggers. [Release desktop installers](https://github.com/tommyri/sideband/actions/workflows/release-desktop.yml)
calls the reusable packaging workflow only after **Run workflow**.

## Release gates

Nothing reaches the desktop update feed or the image registry unless it was
built from a commit on `main` that passed CI in the same run, and a maintainer
approved the publication.

| | Desktop installers and update feed | Server binaries and image |
| --- | --- | --- |
| Dispatch on | `main` only | a `server-vX.Y.Z` tag whose commit is on `main` |
| Version | the `version` input (mutable during development) | from the tag; must equal the `ss-server` crate version |
| Tested | Frontend, dependency audit and platform CI in the release run | Frontend, dependency audit and platform CI in the release run |
| Approval | For matched alphas, approve the `publish-alpha` job once in `desktop-release`. Development installers use two reviews in `desktop-release`. | `server-release` environment, before `publish` |
| Secrets | The publication job uses the updater key in **Sign updater payloads and DMG**. The `desktop-signing` environment supplies Apple credentials to `macos-signing` and the Windows certificate to `windows-signing`. | none; `GITHUB_TOKEN` only |
| Overwrites | same-version assets are replaced; feeds never move backwards | an existing version tag or release fails unless `force` is set; `latest` only moves forward |
| Provenance | `SHA256SUMS` per platform and a build provenance attestation for every asset | `SHA256SUMS` and attestations for the binaries and the image |

After release preparation, the frontend checks, Rust dependency audit, platform
checks, desktop packages and the server images selected for the release start
together. A failure blocks publication, but the other jobs run to the end, so one
run shows every failure. Publication needs all of them to pass. To retry the same
revision, use **Re-run failed jobs**, which keeps the jobs that passed.

The workspace tests cover the desktop crate on Windows x64, macOS arm64 and
Linux x64. An Intel Mac release runs the desktop tests on its Intel runner.
Both Mac architectures share one notarization job when selected together. Signing
starts when every selected desktop package is built.
Standalone desktop test builds run the desktop tests on every selected runner.

Every job that publishes or reads a release secret starts with a ref check and
then asks the GitHub API whether its environment has the expected policy
(`node scripts/release-gate.mjs environment NAME`). Until the environments below
are set up, those jobs fail before any secret is read.

These checks live in workflow files, and a branch can change its own workflow
files. The boundary is the environment: its secrets are given only to jobs on
the allowed ref, and environments with required reviewers wait for approval.
The checks make the trusted workflow on `main`
fail closed when that configuration is missing or loosened. Two limits remain
and are not fixed by any workflow file:

- Any branch with write access can dispatch a workflow that uses `GITHUB_TOKEN`
  with `contents: write` or `packages: write` to change releases or push to
  GHCR. Restrict who has write access; protect `main` and `server-v*` tags.
- Steps in one job share a runner. A build script or proc macro can leave a
  background process, a changed script or a PATH shim behind for later steps of
  the same job. This is why the updater key, the Apple credentials and the
  Windows certificate are used only in jobs on fresh runners that run no build
  output and no dependency code. The platform build jobs are in no environment
  and get no secret. See [Windows](#windows) for how the Windows installers are
  bundled and signed after the build.

### One-time GitHub setup (repository admin)

Do these in **Settings** of `tommyri/sideband`. None of them can be done from a
workflow.

1. **Environments → New environment `desktop-release`.**
   - Required reviewers: add yourself. Leave *Prevent self-review* off while
     you are the only maintainer.
   - Deployment branches and tags: **Selected branches and tags**, add the
     branch rule `main`. No other rules.
   - Environment secrets: `TAURI_SIGNING_PRIVATE_KEY`,
     `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (see below).
2. **New environment `desktop-signing`.** No reviewer. Platform signing runs during
   packaging on `main`. Selected branches and tags: branch `main` only. Environment
   secrets, only when you configure OS signing (see
   [operating-system signing](#optional-operating-system-signing)):
   `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
   `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`, `APPLE_API_PRIVATE_KEY`,
   `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`. Do not add
   `APPLE_ID`/`APPLE_PASSWORD`: notarization no longer accepts them.
3. **New environment `server-release`.** Required reviewer: yourself.
   Selected branches and tags: add a **tag** rule `server-v*`. No secrets.
4. **Repository secrets: none.** Delete any of the names above from
   *Secrets and variables → Actions → Repository secrets*; a repository secret is
   readable by a workflow on any branch. Keep the repository *variable*
   `TAURI_UPDATER_PUBLIC_KEY`; it is public.
5. **Rules → Rulesets.** `main` currently has no protection, so "on `main`"
   only means "pushed by someone with write access".
   - Branch ruleset for `main`: block force pushes and deletion, require a pull
     request. Put yourself in the bypass list if you merge locally and push.
   - Tag ruleset for `server-v*`: restrict creations, updates and deletions,
     with only yourself in the bypass list.
6. Check the result with the same API the workflows use:

   ```sh
   for e in desktop-release desktop-signing server-release; do
     gh api repos/tommyri/sideband/environments/$e \
       --jq '{name, rules: [.protection_rules[].type], policy: .deployment_branch_policy}'
     gh api repos/tommyri/sideband/environments/$e/deployment-branch-policies \
       --jq '[.branch_policies[] | "\(.type):\(.name)"]'
   done
   ```

   `desktop-release` and `server-release` must list `required_reviewers`, and
   each must show exactly one rule: `branch:main`, `branch:main` and
   `tag:server-v*`.
7. Dispatch **Release desktop installers** on any branch other than `main`.
   It must fail in `approve-desktop-build` (environment branch policy, or the ref check)
   without running any step that reads a secret. Note the run URL in T-097.

The existing `build-<run>-amd64`/`-arm64` tags in
`ghcr.io/tommyri/sideband-server` came from the old workflow. They point at the
same manifests as `0.0.1` and `latest`: deleting those package versions deletes
those images too. Leave them, or delete the whole `0.0.1` index and its two
platform manifests together once nothing pulls `0.0.1`.

## First-time updater setup

Updater signatures are separate from Apple/Windows code signing. Generate the
production key once on a trusted machine, outside the repository:

```sh
pnpm --dir apps/desktop tauri signer generate --write-keys /secure/path/sideband.key
```

Back up the private key and password securely. Never commit them. Configure:

| GitHub setting | Value |
| --- | --- |
| Repository variable `TAURI_UPDATER_PUBLIC_KEY` | Complete contents of `sideband.key.pub` (base64 text, not a path) |
| `desktop-release` environment secret `TAURI_SIGNING_PRIVATE_KEY` | Complete contents of `sideband.key` |
| `desktop-release` environment secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Key password; empty only for an unencrypted key |

Keep this keypair stable. Changing the public key prevents already-installed
clients from trusting new updates; key rotation needs an explicit migration or
manual reinstall. Missing keys fail update-enabled packaging; they never produce
an unsigned automatic update. Select **Create signed auto-update packages = false**
for the existing manual test-installer path.

### Where signing happens

The platform builds run `tauri build` with the public key and endpoint only.
`scripts/build-test-desktop.mjs` refuses to start if an updater key, Apple or
Windows certificate, or notarization credential is in its environment, and
Tauri's own updater signing is off (`createUpdaterArtifacts: false`). macOS
builds are always ad-hoc signed there; Developer ID signing happens in
`macos-signing` (see [macOS](#macos)). For an update-enabled release the Windows
build runs `tauri build --no-bundle`, and `windows-signing` bundles and signs the
installers (see [Windows](#windows)). The installers are the update payloads
on Windows and Linux; on macOS the script writes `Sideband-test-X.Y.Z.app.tar.gz`
in Tauri's layout. `build-info.json` lists the payloads unsigned.

The `publish` job then, on a fresh runner:

1. installs the locked Tauri CLI with `pnpm install --frozen-lockfile --ignore-scripts`,
   so no dependency code runs;
2. **Sign updater payloads and DMG** is the only step given `TAURI_SIGNING_PRIVATE_KEY`.
   It runs `tauri signer sign --app-version X.Y.Z` per file with an
   environment of just `PATH` and the key, then verifies each signature against
   `TAURI_UPDATER_PUBLIC_KEY`;
3. **Verify and name release assets** checks every file against its
   `build-info.json` checksum (corruption between jobs; see below), checks each
   signature against the public key and the release version again, and writes the
   per-platform `SHA256SUMS`, feeds and a `.minisig` file for each signed download;
4. attests every asset with `actions/attest`, then uploads.

**What the separate signing jobs do and do not protect.** They keep the keys
away from code that runs during the build: build scripts, proc macros and
dependency install scripts. They do not check what the build produced.
`build-info.json` and its checksums are written by the same build job as the
packages, so comparing against them catches corruption between jobs, not
tampering, and the signing jobs sign whatever the build produced. The trust
boundary is the build's inputs: a reviewed commit on `main`, the locked
`Cargo.lock` and `pnpm-lock.yaml` dependency graph, and the pinned actions and
toolchains. A compromised dependency can still ship code inside a signed
release. It cannot take the signing keys with it.

A private key that does not match the configured public key stops the run before
anything is uploaded.

The public key and HTTPS endpoint are compiled into the native app. The webview
cannot choose an endpoint, key, URL, version, or package to install. Tauri verifies
the downloaded signature and its signed version before installation. No update is
installed automatically. The app checks on startup and every six hours.
Outside voice, **Install and restart** starts the update. During a call,
**Download update** verifies the package in memory and waits for **Leave voice
and restart**. Closing Settings keeps the call running. Changing channels
discards the staged package. Stop any local audio test before installing.
The updated app can offer **Rejoin muted** for the previous membership and
room. It never joins or resumes a screen share automatically.
A failed download/signature check can be retried. Existing 0.0.1 builds without the
updater need one manual installation of an update-enabled build.

## Cut a development release

Dispatch from `main`, then approve twice in the run page's **Review deployments**:
once for `approve-desktop-build` (starts the builds and CI) and once for `publish` (signs and
uploads, after every build and CI job passed). Select a version, OSes, optional
Intel Mac runner, and whether to enable signed updates. Windows produces NSIS `.exe` and WiX `.msi`; macOS produces `.dmg`, app
ZIP and (for updates) `.app.tar.gz`; Linux produces `.deb` and `.AppImage`.
Windows and Apple Silicon macOS are selected by default. Intel macOS and
[experimental Linux desktop packages](desktop-releases.md) are opt-in.
No release is declared stable by this workflow.

```sh
gh workflow run release-desktop.yml --ref main \
  -f version=0.0.2 -f updates=true \
  -f windows=true -f macos=true -f macos_intel=false -f linux=false
```

The existing `vX.Y.Z` prerelease and selected-platform downloads can still be
replaced. Unselected platforms are preserved. A client only offers **newer**
versions: replacing 0.0.1 does not update an installed 0.0.1. Reinstall it manually,
or publish 0.0.2. Avoid mutable versions once stable releases begin.

Each OS/architecture has its own static Tauri JSON feed under the prerelease tag
`desktop-updates` (for example `aarch64-apple-darwin.json`). This deliberately avoids
GitHub's `latest` selector, which excludes prereleases. A Windows-only publication
does not advance Mac/Linux versions. Windows feeds distinguish MSI and NSIS.
Older-version publication never moves a platform feed backwards.

In **Settings → Updates and build**, testers can choose **Stable** (`desktop-updates`)
or **Alpha** (`desktop-alpha-updates`). The selection is saved on this computer.
Each build initially follows the channel it shipped with. Switching checks the selected
feed using the same platform, installer type and signing key. A newer installed version
stays installed until its selected feed publishes a newer one. **Copy build info**
includes the version, original build channel, full revision, target, build origin and
profile, and the selected update channel.

Updater payload names include the source commit and content hash. Keep those
assets: installed clients may have cached a previous feed. Regular human-facing
installer names remain replaceable. Feeds upload last, after all referenced
payloads succeed; publication is not transactional, so rerun a failed publication.
Source identity/checksums remain attached to each platform download.

## Check an alpha candidate

1. During integration, push the working branch and run
   [CI](https://github.com/tommyri/sideband/actions/workflows/ci.yml)
   on that branch before merging. For example, run
   `gh workflow run ci.yml --ref "$(git branch --show-current)"`.
   Verify the run's commit. Frontend, dependency and platform checks start
   independently. A failed lint still lets workspace tests report failures.
   Windows repeats two-client revocation ten times and Linux repeats Cinema
   at both sizes twice. The first error fails the job. This workflow cannot
   publish.
2. Prepare the version and notes as described below. Follow the
   [development setup](../CONTRIBUTING.md#development-setup). Install
   `cargo-deny` and Bash, then run `pnpm exec playwright install --only-shell chromium`
   in `apps/desktop` after installing dependencies. Linux hosts may need
   `--with-deps`. Run `just check-alpha` from the repository root.
3. Read the combined failure list. The command checks release inputs,
   [tracked-file hygiene](publishing.md), formatting,
   workspace lint, route authorization, docs, dependencies, packaging scripts,
   frontend checks, the production Chromium suite and workspace tests. It uses
   locked Cargo and frozen pnpm dependencies. It needs network access for the
   advisory database and any missing packages. It uses no signing credentials.
4. Use the passing **clean** commit for publication. Results with local edits
   are provisional. Recheck after changes, run the
   [public repository checks](https://github.com/tommyri/sideband/actions/workflows/public-repo.yml)
   and confirm `main` matches the checked revision. The release repeats its
   own checks, packaging, signing and approval.

### Investigate a failed attempt

Find the first failing assertion and save its log before a retry. For a
volume placement timeout, inspect the reported geometry and focus, then
download the `viewer-traces-<runner>-<attempt>` artifact within seven days. Open
the zip with `pnpm exec playwright show-trace /path/to/trace.zip` from
`apps/desktop`. Local traces go under `reports/`. For session revocation,
compare live counts after deletion and around the sweep. Each position
represents one client. Keep tokens out of reports.

The session sweep test waits for both clients to receive their roster pages.
A page requested after deletion can discover the revocation and sign a
client out before the sweep. The separate paging tests cover that path.

To investigate audio stalls after reconnect, run
`cargo test --locked -p ss-client-core --lib reconnect_resumes_audio`.
Compare sender tick delay with the packet samples. A group of early packets
arriving together can indicate blocking setup on the media worker. The
95th percentile must stay below 20 ms and the maximum below 60 ms in
each direction, with at most two missing datagrams per direction.

Fix reproducible failures and rerun checks on the new revision. For an
unexplained intermittent failure, retry the failed jobs once on the
same revision after reviewing evidence. If it repeats, investigate before
retrying. For the next three alphas record local check duration, dispatch to
review time, attempt count and total time in canceled jobs separately.

## Publish a matched alpha

To enable **Get Sideband** in a future paired release, first review the
website’s public HTTPS origin and test the [guest installation checks](desktop-releases.md#guest-installation-checks).
Set the repository variable `SIDEBAND_DOWNLOAD_ORIGIN` to that bare origin
before building. Leave it unset until the site can handle an unavailable
build. An unset variable or an unpaired build keeps the host-assisted route.

The paired workflow appends `/download/<full Git revision>/` once. It passes
the resulting URL to the server as `SIDEBAND_INSTALL_URL` and the desktop
as `VITE_SIDEBAND_INSTALL_URL`. Neither artifact takes this value from a
server operator at runtime. Website release review and deployment remain
separate. Only expose verified installers for the same alpha and commit.

Before upgrading from alpha.2, have password-only members link their accounts
while both the app and server still run alpha.2. Verify the owner can sign in
with a profile. Take a [restorable backup](../deploy/README.md#backup-and-restore)
including separate copies of `config.toml` and `tls/`. Keep the old image.
If the upgrade fails, restore the pre-upgrade data before restarting the old
version. An older server cannot undo the migrations.

Write `docs/releases/<version>.md` in the release commit. Follow the
[alpha.10 example](releases/0.1.4-alpha.10.md). Start with one short `#` headline
about what someone can do, then the publication date on its own line
(`30 December 2026`). Use `##` headings for features people recognize and
one `- ` bullet per change. Separate blocks with blank lines. Name the setting
or action when it helps. Put required upgrade steps near the top and keep
host instructions separate from everyday use.

Choose **Publish alpha** on `main` once it contains the reviewed commit. Use
the version from `crates/ss-server/Cargo.toml`. Leave the notes field blank
to use the file for both the release page and the updater. A manual override
only changes the announcement. The workflow adds the source revision and
image tag to the release page. From a matching checkout of `main`, this
command queues the same workflow.

```sh
gh workflow run release-alpha.yml --ref main -f version=0.1.4-alpha.10
```

The workflow runs preflight and platform CI once, packages Windows x64 and
Apple Silicon installers, and smoke-tests the Linux amd64 and arm64 images.
When those jobs pass, open **Review deployments** and approve **desktop-release**
once for **Publish alpha installers, update feeds and Docker image**. This job
signs and verifies the desktop update payloads, pushes and attests the versioned
Docker image, then publishes the installers and updates the alpha feeds.
If any job fails, the run ends without requesting approval.
The image uses only the exact alpha tag. The GitHub prerelease and both signed
update manifests reference the same commit. Reruns can finish a draft and
repair a feed. Use a fresh alpha number for changes to published binaries.
Update the server manifest, workspace dependency requirements and Cargo
lockfiles together. Put the same version in `deploy/docker-compose.yml` and
`deploy/docker-compose.nginx.yml`; the release stops if they differ. Packaging supplies the desktop version at build time.

Install the first alpha from its GitHub release. **Settings → Updates and build** checks
`desktop-alpha-updates` for that platform, with separate NSIS and MSI payloads
on Windows. The version signed by the updater includes the alpha suffix.
From the 0.1.4 series, native MSI and macOS build numbers allocate 100 slots per
patch (alpha 1 through 99, followed by the final). The patch range is 0–654.
To test an in-app upgrade, start on alpha.9 with the Alpha channel selected.
After alpha.10 is published, choose **Install and restart** on each machine.

On the VPS, put the exact tag in the existing Compose environment, for example
`SIDEBAND_IMAGE=ghcr.io/tommyri/sideband-server:0.1.4-alpha.10`. Use your usual
Compose files, service name and port overrides. The stock service uses
`docker compose pull sideband` and `docker compose up -d sideband`.
If you pin by digest, replace the old digest with the verified alpha.10
digest too. Reuse the existing data volume.

After installing the matching builds, run the [desktop alpha test checklist](alpha-test-checklist.md) and record the results for that release.

Last, update the download page: run `node release.mjs VERSION` in `website/`, merge
the change and deploy the site. See [the website's README](../website/README.md#hosting).

## Release the server

1. Set `[package] version` in `crates/ss-server/Cargo.toml` to the new version and
   merge that to `main`. The binary reports this version; the tag must match it.
2. Tag the merged commit and push only the tag:

   ```sh
   git tag server-v0.1.0 <commit-on-main>
   git push origin server-v0.1.0
   ```

3. Dispatch on the tag, not a branch:

   ```sh
   gh workflow run release-server.yml --ref server-v0.1.0
   ```

4. Approve `publish` in the `server-release` environment once CI and both
   architecture builds have passed.

The `gate` job refuses a ref that is not a `server-vX.Y.Z` tag, a tagged commit
not on `main`, a tag that does not match the crate version, and an existing image
tag or GitHub release for that version. To replace an existing version during
development, dispatch again with `-f force=true`. `latest` moves only when the
version is at least the one `latest` already carries (its
`org.opencontainers.image.version` label), even when forced. `publish` repeats
these checks before pushing.

Each architecture is built and smoke-tested on its own native runner; nothing is
pushed from there. `publish` builds the two-platform image from those same
binaries and `deploy/Dockerfile.release` (which only copies files), pushes it as
one index tagged `X.Y.Z`, `sha-<commit>` and possibly `latest`, attests the
index, and creates the GitHub release with both binaries, the systemd unit and
`SHA256SUMS`. No per-architecture tags are created.

## Verify a download

Each desktop platform has `Sideband-X.Y.Z-<platform>-SHA256SUMS`; the server
release has `SHA256SUMS`. Check a download against it, then check that GitHub
Actions built it from `main` (desktop) or the release tag (server):

```sh
shasum -a 256 --check --ignore-missing Sideband-0.1.0-macos-arm64-SHA256SUMS
gh attestation verify Sideband-0.1.0-macos-arm64.dmg --repo tommyri/sideband \
  --signer-workflow tommyri/sideband/.github/workflows/release-desktop.yml \
  --source-ref refs/heads/main

sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify ss-server-x86_64-unknown-linux-musl --repo tommyri/sideband \
  --signer-workflow tommyri/sideband/.github/workflows/release-server.yml \
  --source-ref refs/tags/server-v0.1.0
gh attestation verify oci://ghcr.io/tommyri/sideband-server:0.1.0 --repo tommyri/sideband \
  --signer-workflow tommyri/sideband/.github/workflows/release-server.yml \
  --source-ref refs/tags/server-v0.1.0
```

After alpha.10, the Windows installers, the DMG and the updater archive also have
a `.minisig` file, made with the updater key. Its public half is
[`website/public/sideband.pub`](../website/public/sideband.pub):

```sh
minisign -Vm Sideband-0.1.0-macos-arm64.dmg -p sideband.pub
```

Without `--signer-workflow` and `--source-ref`, `gh attestation verify` accepts
an attestation from any workflow on any branch of the repository. A checksum
file from the same release only shows the download is intact; the attestation
shows where it was built. Updater payloads are also verified by the app against
the compiled-in public key before installation.

## Optional operating-system signing

### macOS

Without credentials, builds are ad-hoc signed and not notarized. Gatekeeper and
Input Monitoring persistence across updates are **not** accepted in this mode.
For Developer ID distribution configure these secrets:

- `APPLE_CERTIFICATE`: base64-encoded exported Developer ID Application `.p12`.
- `APPLE_CERTIFICATE_PASSWORD`: password for that `.p12`.
- `APPLE_SIGNING_IDENTITY`: full Developer ID Application identity, as
  `security find-identity -v -p codesigning` prints it.
- Notarization, optional but needed for Gatekeeper: an App Store Connect API key
  (*Users and Access → Integrations → App Store Connect API*, role Developer):
  `APPLE_API_KEY_ID` (the key ID), `APPLE_API_ISSUER` (the issuer ID) and
  `APPLE_API_PRIVATE_KEY` (the complete contents of `AuthKey_<id>.p8`).

These are `desktop-signing` environment secrets. They are used only by the
`macos-signing` job of the desktop build workflow, which runs after the platform
builds on a fresh macOS runner and runs nothing the build produced. The build
output is downloaded, checked and unpacked before any secret is on that runner.
No step before the keychain import references a secret, and
`scripts/build-test-desktop.test.mjs` checks this and the step order:

1. ref and environment checks, as in the other release jobs;
2. downloads the ad-hoc macOS packages into their own directory;
3. `build-test-desktop.mjs unpack-macos`, which refuses to start if a signing
   secret is in its environment, calling only `/usr/bin` tools:
   - checks that each package is a regular file matching `build-info.json`
     (corruption between jobs only: the same build job wrote both);
   - reads the app ZIP's directory itself and compares it with `zipinfo -1`.
     Each entry's local header, and data descriptor if any, must agree with
     the directory (method, flags, CRC, sizes); only store and deflate are
     accepted, and entries may not overlap. Link targets are read with a
     4 KiB bound and checked against their CRC. It refuses absolute paths,
     `..`, absolute link targets, links that leave the bundle when followed
     component by component through the other links (as the filesystem
     would, with a loop limit), any entry written through a link, duplicate
     paths (case-folded), special files, setuid bits, `__MACOSX` sidecars,
     and anything outside a single top-level `<Name>.app/` directory.
     Relative links inside the bundle (framework `Versions/Current`) are
     allowed;
   - extracts with `ditto --norsrc --noextattr --noqtn --noacl`, so no
     resource forks or attributes are applied, into a fresh private temporary
     directory outside the checkout. The result is checked again: the `.app`
     must be a real directory and every link must resolve inside it. The tree
     on disk must equal the validated listing, with the same paths, types and
     link targets, and nothing extra;
4. records the checkout and `node`: `git status --porcelain --ignored
   --untracked-files=all` must be empty, and the job notes the path and
   SHA-256 of the `node` binary;
5. the first step with secrets: imports the `.p12` into a temporary keychain
   in its own private directory and checks that it holds
   `APPLE_SIGNING_IDENTITY`. Without `APPLE_CERTIFICATE` it stops here and the
   ad-hoc packages are left as they are; an API key without a certificate fails
   the run. The `.p12` password is on `security import`'s command line, the one
   secret that still is, with no build output ever executed on this runner;
6. rechecks the checkout and the `node` hash in the same step that then runs
   `build-test-desktop.mjs sign-macos` with that `node`. The tree and
   checksums are checked once more, then the app is re-signed with the
   Developer ID, hardened runtime and `apps/desktop/src-tauri/Entitlements.plist`
   from the checkout, after its extended attributes are cleared. The app ZIP,
   the updater archive and the DMG are rebuilt from that app (nothing from the
   build is mounted; the build's DMG and updater archive are discarded) and the
   DMG is signed. The API key is written to a `0600` file in another private
   directory, the DMG is submitted with
   `xcrun notarytool submit --key --key-id --issuer --wait`, the key is
   deleted, and the DMG is stapled. `build-info.json` and `SHA256SUMS` are
   rewritten;
7. always deletes the keychain and the unpacked app, then replaces the
   platform's build artifact, so the release signs the updater payload,
   checksums, attests and uploads the signed, stapled packages.

The DMG is created by `hdiutil`
with the app and an Applications link, without the window layout of Tauri's
DMG. The app inside is notarized by the DMG submission, but the app ZIP and
updater archive are not stapled, so their first launch needs Gatekeeper to reach
Apple. This path has run here only with an ad-hoc identity, not with a real
Developer ID or notarization.
Keep the bundle identifier `com.sideband.desktop` (new after alpha.10) and signing team stable to
preserve macOS permission identity. The existing hardened-runtime audio-input
entitlement and microphone usage description are retained.

Validate an installed release using `codesign --verify --deep --strict`,
`spctl --assess --type execute` on the app bundle, and `xcrun stapler validate` on the DMG.
Verify Input Monitoring permissions survive N→N+1, including background PTT.

### Windows

Optional `desktop-signing` environment secrets `WINDOWS_CERTIFICATE` (base64 PFX)
and `WINDOWS_CERTIFICATE_PASSWORD`. They are used only by the `windows-signing`
job of the desktop build workflow, which runs for update-enabled releases. Tauri
signs while it bundles, not after: it patches the executable per installer type
and signs it, signs the NSIS plugin DLLs, has NSIS sign the uninstaller while the
installer compiles (`!uninstfinalize`), signs the WiX extension DLLs, and signs
both installers. Signing only the finished installers would leave the executable
and the uninstaller inside them unsigned. So the build and the bundling are split:

1. The Windows build job runs `tauri build --no-bundle` (through
   `build-test-desktop.mjs --no-bundle`) with no certificate and no environment.
   It uploads `sideband-desktop.exe`, `build-info.json` and `SHA256SUMS` as
   `sideband-unbundled-x86_64-pc-windows-msvc-<commit>`. That name is not a
   release asset: `publish` downloads only `sideband-test-*`.
2. `windows-signing` runs on a fresh `windows-2025` runner in `desktop-signing`.
   After the ref and environment checks, and before any secret,
   `build-test-desktop.mjs prepare-windows`:
   - refuses to start if a signing secret is in its environment;
   - requires the download to be exactly those three regular files (no
     directories, links or junctions), `build-info.json` to list only the
     executable, both checksum files to match, and the identity to be this
     run's: commit, version, `x86_64-pc-windows-msvc`, release profile, not
     dirty, built on GitHub Actions. As on macOS, this catches corruption
     between jobs, not tampering;
   - requires an x64 PE32+ executable with an empty certificate table (not yet
     signed) and Tauri's unpatched bundle-type marker;
   - copies it into a fresh temporary target directory outside the checkout;
   - downloads only `@tauri-apps/cli` and `@tauri-apps/cli-win32-x64-msvc` at the
     version `apps/desktop/pnpm-lock.yaml` pins, from the npm registry, and
     checks each tarball against the lockfile's sha512 integrity before it is
     read. The CLI has no other dependency and no install script. Its tarballs
     are read by the script itself: only regular files and directories under
     `package/`, no links, `..`, absolute paths or duplicates. No package
     manager runs;
   - runs `rustc -vV`, so rustup installs any toolchain component now rather
     than later.
3. It records that the checkout is clean (`git status --porcelain --ignored
   --untracked-files=all`) and the path and SHA-256 of `node`.
4. The first step with secrets imports the PFX into the runner user's
   current-user store, not exportable, from its own temporary directory, which
   it then deletes. The PFX must hold exactly one code-signing certificate with
   its private key. Without `WINDOWS_CERTIFICATE`, nothing is imported and the
   installers are bundled unsigned in this job.
5. In one step it rechecks the checkout and the `node` hash, then runs
   `build-test-desktop.mjs bundle-windows` with that `node`. That checks the
   download again, the staged executable's hash, and that the extracted CLI is
   byte for byte the contents of its checked tarballs with nothing added. It
   refuses a Tauri configuration with `build.beforeBundleCommand` (a package
   script) or `bundle.windows.signCommand`. Then it runs `tauri bundle --bundles
   nsis,msi` with the build's configuration plus the certificate thumbprint,
   SHA-256 and the DigiCert timestamp service. `tauri bundle` compiles nothing:
   it runs `cargo metadata --no-deps`, `rustc -vV`, signtool from the Windows
   SDK, and the NSIS and WiX tools it downloads and checks by hash. It writes
   the installers with a new `build-info.json` and `SHA256SUMS`.
6. It always removes the imported certificates and their keys and the staged
   files. Then, with the key gone, it runs `signtool verify /pa` on both
   installers and on the executable from an administrative image of the MSI
   (`msiexec /a`, which installs and runs nothing), and checks each signer's
   thumbprint.
7. It uploads the installers as `sideband-test-x86_64-pc-windows-msvc-<commit>`,
   which `publish` signs for the updater, checksums, attests and uploads.

`scripts/build-test-desktop.test.mjs` checks that no step of `windows-signing`
before the import references a secret, the step order above, that the job runs
no `pnpm`, `npm`, `cargo build` or other install or build command, that only it
references `WINDOWS_CERTIFICATE`, and that the build job has no environment or
secret and skips bundling exactly when `windows-signing` runs.

Not verified inside the job: the NSIS uninstaller (written only when the
installer runs) and the executable inside the NSIS installer. Check those on a
test machine after installing:

```powershell
signtool verify /pa /v "$env:LOCALAPPDATA\Sideband\sideband-desktop.exe"
signtool verify /pa /v "$env:LOCALAPPDATA\Sideband\uninstall.exe"
signtool verify /pa /v .\Sideband-X.Y.Z-windows-x64-setup.exe
signtool verify /pa /v .\Sideband-X.Y.Z-windows-x64.msi
```

The NSIS installer installs per user by default; for a per-machine install the
folder is under `$env:ProgramFiles`. Sidecars or resources added later would be
bundled from the checkout or not at all: they are not part of the upload, and
the upload check refuses extra files.

Hardware-token and cloud signing are not wired by this PFX path. A remote
signing service would not need this split to keep the key off the runner, but
called from the build job it would still sign for any build script there.
Without a certificate, document and expect SmartScreen warnings; updater
signatures do not establish Windows publisher reputation.

### Linux

Linux desktop packaging is experimental. Profile creation requires a running
Secret Service provider. Backup file recovery and installed packages still
need qualification. Linux server builds are unaffected.

Build baseline is Ubuntu 24.04 x64. Debian packages declare PipeWire and ALSA
runtime dependencies and use package-manager/manual upgrades. Automatic updates
are enabled only when running an AppImage (`APPIMAGE` environment present).
The AppImage explicitly includes `libpipewire-0.3.so.0` under `usr/lib` because
runtime-loaded libraries can otherwise escape dependency discovery. The host
still supplies its audio service, session/portal support and compatible system
libraries; validate on the target distro rather than claiming universal portability.

## Acceptance still requiring installed machines

1. Install fresh macOS arm64/Intel, Windows NSIS/MSI and Linux AppImage/deb packages.
2. Using the same keypair, publish test versions N and N+1; check the prompt,
   notes, explicit install/restart, retained servers/settings and new build identity.
3. Try offline checks/downloads, wrong signatures/keys, and interrupted downloads;
   installation must not begin on failed verification.
4. Publish one platform only, rerun the same version, and publish an older version:
   other platforms must remain usable and clients must not downgrade.
5. Validate macOS Gatekeeper/notarization/TCC with the real Developer ID identity,
   Windows publisher/signature behavior, and Linux runtime dependencies.

T-018 remains the voice-quality release gate. T-057 stays in progress until these
installed upgrade and OS-signing acceptance checks have evidence.

References: [Tauri updater](https://v2.tauri.app/plugin/updater/),
[macOS signing](https://v2.tauri.app/distribute/sign/macos/),
[configuration](https://v2.tauri.app/reference/config/).
