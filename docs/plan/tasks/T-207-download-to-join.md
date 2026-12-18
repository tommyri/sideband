# T-207 — Resume an invitation after installing Sideband

Status: awaiting-acceptance
Phase: 3
Priority: P1
Size: M
Depends on: T-075, T-203
Paths: `crates/ss-server/`, `crates/ss-proto/`, `crates/ss-client-core/`, `apps/desktop/`, `scripts/release-desktop.mjs`, `.github/workflows/`, `docs/`, separate `sideband-website` repository

## Goal

Someone without the app can get the right desktop build and return to the
same invitation. Keep the guest in control of downloading, launching and
joining. No registration or hosted invitation database is required.

## Work

1. Agree on the handoff with the website's guest downloads work (W-004),
   the deployment plan (W-007) and a reviewed desktop build matching the
   server revision. Keep release selection in the website repository.
2. Review the installed, download, return, phone, unsupported, cancelled
   and expired states in the relevant FigCraft workspaces. Provide a clear
   way back to the original invitation and a manual paste option.
3. Reuse [desktop link handling](T-203-invitation-links.md). Keep the
   invitation out of download URLs, analytics, referrers, persistent web
   storage, installer arguments and release metadata. Require explicit
   user action to reopen the link. Never infer install success from a timer.

## Acceptance criteria

- [x] Verify the existing browser handoff can retry a declined launch
      without saving an invitation. After a reload, reopening the original
      message restores the same address, ports and code.
- [x] Draft the two agreed routes and their recovery states in FigCraft.
      Preserve the prior states and verify prototype links at both sizes.
- [x] Review the app and website drafts together, then implement the
      approved handoff and test it across the two origins.
- [ ] On clean Windows and macOS machines, install the matching build, return
      to the invitation and reach the same destination without retyping.
      Cancelling, closing the tab or denying the launch has a documented retry.
- [x] Check a phone, unsupported processor, missing, mismatched and
      withdrawn releases against synthetic data. Offer no substitute.
- [ ] Verify these states on the deployed site. Let an invitation expire
      during installation. Retry with a new code and the same profile.
      The app still checks trust and confirms membership.
- [ ] Use disposable invitations to check network requests, server logs
      and browser storage for leaks. Link previews cannot consume a use.
      Record time to installation separately from time to first message.

## Progress

**18 December · Implemented locally.** The installed trial is still open.
The [invitation page](../../../crates/ss-server/src/http/join.html) keeps
the original link in memory and supports explicit open, retry and copy.
A clipboard refusal selects the link for manual copying. A phone, reload
or disabled script points back to the host’s message. The [desktop
parser](../../../apps/desktop/src/features/onboarding/invitation-link.ts)
accepts one invitation and validates the separate installation step.
The [release workflow](../../release.md#publish-a-matched-alpha) defaults
to the host-assisted path until a reviewed origin is configured.

- Compared the running pages with the approved desktop, compact and phone
  frames. Checked private host copy, confirmation and fallback at both
  app sizes. Natural text wrapping varies with the address.
- Desktop checks passed with 768 frontend tests and 120 Chromium checks.
  The six [browser invitation checks](../../../apps/desktop/e2e/web-invitation.mjs)
  include tab isolation, keyboard use, split ports, a rejected clipboard
  request, a late permission result, recovery after reload and a phone.
  The desktop invitation subset also passed with a synthetic paired build.
- Server, client, desktop and protocol checks passed, including invitation
  metadata, route headers, preview requests, the configured and unconfigured
  page, and the release scripts. No public site, installer, live credential
  change or invitation use was required for these checks.

**18 December · Cross-site check passed.** Ran the invitation page and
the website’s built W-009 guide at separate intercepted HTTPS origins.
Tried Windows x64 EXE and Apple silicon DMG using synthetic release records.
The invitation tab kept the original split ports and code. The public
guide had no opener or referrer. Neither the site nor the intercepted
installer request received the guest’s invitation or the server address.
Closing the guide caused no launch. **Open Sideband** and **Copy invitation**
both returned the original destination. No installer ran.

**18 December · Both designs and interaction plans approved.** The app,
server and website now share a release convention. Only the paired alpha
build can opt into a reviewed HTTPS origin. The public path is
`/download/<40 lowercase Git hex digits>/`.
The host’s desktop build must match the private server’s release revision
before adding the installation link. The site selects its reviewed files
independently. Ordinary builds keep the instruction to ask the host.

**18 December · Started after `d7e9de2`.** A verified domain already serves
[`/join`](../../../crates/ss-server/src/http/join.html). It removes the private
fragment from the address bar and keeps the invitation in the tab for
**Open Sideband**. Reloading the page loses it. A private server uses a
[direct desktop link](../02-protocol.md#server-invitation-links) and has no
browser landing page. Its original chat message is the way back.

The website’s guest guide now explains the current identity checks. Both
release inputs are empty and the launch plan (W-007) has no public domain
yet. A reviewed release and origin are required for installed acceptance.

### Baseline checks · 18 December

- Three [Chromium checks](../../../apps/desktop/e2e/web-invitation.mjs)
  passed with synthetic links and intercepted app launches. Switching tabs
  and returning left the invitation ready. The second click produced the same
  desktop link. No invitation remained in history state, window name, local
  or session storage, IndexedDB, Cache Storage or cookies. Opening and
  reloading sent only two requests for `/join` without fragments.
- Both [server route tests](../../../crates/ss-server/src/http/join.rs)
  passed, including a preview request, response headers and rejection of
  query parameters. The website's 13 release tests passed with synthetic
  release data. These checks do not exercise an installer or a published site.
- `d7e9de2` is 161 commits ahead of the local `v0.1.4-alpha.2` tag
  (`930e7de`). The server package version still reads `0.1.4-alpha.2`.
  Require a reviewed version **and full commit** for any offered download.
  At baseline the [packaging job](../../../.github/workflows/package-server.yml)
  did not embed that commit. Paired builds can now include the public path.

### Approved direction · 18 December

1. **Verified domain.** Keep **Open Sideband** on the invitation. **Get
   Sideband** opens the download site in a separate tab without a referrer
   or access to the original window. Return to the original tab and open
   Sideband explicitly. Offer **Copy invitation** for a manual paste. If
   the tab closes or reloads, reopen the original message.
2. **Private server.** Give the guest installation help in **Copy
   invitation**. Keep **Copy link** as the direct desktop link. Return
   to the host's message to open that link or paste the whole message.
   The install instruction must never supply a server address, change
   verification or become a second invitation.
3. **Website.** Only a public release identifier can accompany the visit.
   Match the reviewed version and revision. Keep the processor choice
   explicit. Until a site and matching release are approved, ask the host
   for the installer. Replace the old fingerprint advice with the current
   review and join steps.

## FigCraft review

**Approved · 18 December.** In the [app workspace](../../design/Sideband%20workspace.figcraft),
open **Join a server** or **Interaction plan**. The [replay script](../../design/replay/install-return.py)
builds 49 screens, 19 entry points and three interaction boards on the
workspace from before this task. Both replays reproduced the approved
workspaces from their respective Git revisions. Every state below except
the phone and boards ends in **· desktop** (1440 × 900) or **· compact**
(760 × 600).

| Section | Frames |
|---|---|
| Join a server → Install and return · #207 | **Browser ·** Invitation, Back in this tab, Open again, Copied, Copy blocked, Ask the host, Keyboard focus, Reopened without link, No script, Copied without download. Also **Browser · On a phone** (390 × 844). |
| Join a server → Private invitation · #207 | **Private ·** Host, Copied message, Copied link, Full message, Host without download, Message without download, Return to message, Copied link without download. |
| Join a server → After installation · #207 | **After install ·** Review web link, Review direct link, Paste web link, Paste message, Expired invitation, New code. |
| Interaction plan → Install and return · #207 | **Leave the invitation open**, **Return from a private message**, **Recover without starting over**. |

1. From **Browser · Invitation · desktop**, choose **Get Sideband**.
   The prototype skips to the original tab on return. Try **Open Sideband**
   → **Find server** or **Copy invitation** → confirmation → paste field.
   Select the hint under the actions to simulate a cancelled launch.
2. From **Private · Host · compact**, choose **Copy invitation**, then
   select the confirmation to see the sample chat. Select the install
   link to simulate returning, then the direct link or paste instruction.
   **Copy link** skips the installation text.
3. In **After install · Expired invitation · compact**, select the code
   to simulate a replacement, then **Join with profile**. The app learns
   of rejection on Join. The browser cannot check expiry.

### Matching website guide

The separate `sideband-website` repository tracks **W-009 · Return to an
invitation after installing** in `docs/plan/W-009.md`. In `docs/design/Sideband
website.figcraft`, open **Return to your invitation (W-009)**.
From **Return · Choose a computer · Windows suggested**, select **Windows**
→ **Install and verify** → **Download EXE**. Repeat with **macOS suggested**
and Apple silicon. The two workspaces simulate the tab change independently.
No real launch, clipboard, installer, private server or live download is used.

The website's 38 frames include a phone, narrow desktop, keyboard and
no-script layouts, alternate formats, unavailable builds, withdrawal and
**Return to your invitation · Interaction plan**. Its design guide lists
the exact frame names. The desktop and website replay checks cover the
return paths, alternate copy choices and prototype links. The website design
checks passed. The previous invitation states remain archived for reference.

Continue with the [installed checklist](../../alpha-test-checklist.md#install-from-an-invitation)
and [reviewed release checks](../../desktop-releases.md#guest-installation-checks).
