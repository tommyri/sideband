# T-131 — Make experimental Linux desktop packages opt-in

Status: done
Phase: 3
Size: S
Depends on: T-075, T-097
Paths: `.github/workflows/release-desktop.yml`, `scripts/release-desktop.mjs`, `scripts/release-desktop.test.mjs`, `README.md`, `docs/desktop-releases.md`, `docs/release.md`, `docs/testing-app.md`

## Goal
Keep Linux desktop builds available for testing while a clean installation
cannot create the profile required to join. Before this change, the manual
desktop release selected Linux by default. The matched alpha excluded it.

## Scope
- Make Linux desktop packaging an explicit selection in a manual release.
  Keep explicit Linux test builds and Linux CI coverage working. Check both
  workflow dispatch and reusable workflow defaults.
- Show the first-run limitation and the experimental status alongside the
  download and install instructions. Point to [T-134](T-134-linux-profile-recovery.md)
  for the evidence needed to reconsider the default.

## Out of scope
Linux server builds, existing release artifacts, signing rules and update feeds.

## Acceptance criteria
- Local release selection tests cover the default, Linux only, all desktop
  platforms and matched alpha. Default and alpha exclude Linux desktop.
  Explicit Linux selection still produces the deb and AppImage build jobs.
- The existing server build matrix and Linux platform checks are unchanged.
  Verify with workflow fixtures and `node --test scripts/release-desktop.test.mjs`
  without publishing artifacts.
- A reader can tell before installing which Linux desktop capability is
  missing and that self-hosting on Linux is supported.

## Notes from implementation
- The manual installer workflow now selects Windows and Apple Silicon by
  default. Both reusable workflows already defaulted Linux off. Explicit
  Linux selection still builds the deb and AppImage. Standalone test builds,
  matched alphas, Linux CI, server builds, signing and feeds are unchanged.
- The README, installation instructions, workflow input and generated
  development release notes flag the missing Linux profile support. Also
  corrected the example in `docs/release.md` that opted into Linux.
- The new fixture failed against the old manual default. After the change
  all 14 release script tests passed, including Linux only, all platforms
  and matched alpha. The combined packaging, toolchain and release suites
  passed 63 tests. A Linux-only synthetic package staged locally with both
  installers and the warning. `just doc-links` passed.
- No workflow was dispatched and no artifact was published. T-134 owns
  native installation checks before the Linux default is reconsidered.
