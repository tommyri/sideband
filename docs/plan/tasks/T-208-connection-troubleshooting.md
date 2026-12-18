# T-208 — Help a guest recover from a failed connection

Status: awaiting-acceptance
Phase: 3
Priority: P0
Size: M
Depends on: T-203, T-204, T-205
Paths: `apps/desktop/src/features/onboarding/`, `apps/desktop/src/features/startup/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`, `crates/ss-net/src/`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

Help a friend understand where joining stopped, try the right next step
and give the host useful information without sharing the invitation. Keep
the [invitation](T-203-invitation-links.md), [identity checks](T-204-server-verification.md),
[chosen names](T-205-first-profile.md) and [preferred membership](T-193-preferred-server.md)
intact.

## Progress

**18 December · Awaiting the Windows guest check.** Compared the running
join and summary views with FigCraft at both sizes. The [invitation checks](../../../apps/desktop/e2e/invitation.mjs)
exercise a failed HTTPS request after a reviewed invitation,
clipboard denial and loss of connection after profile creation. They
verify both requests use the same invitation, account and username.
The [reconnect checks](../../../apps/desktop/e2e/preferred-server.mjs) cover
saved and preferred membership, late replies and the identity stop.
The [installed trial](../../alpha-test-checklist.md#connection-help-and-problem-reports)
remains open. Do not record a real invitation or host address.

**18 December · Connection help implemented.** Discovery now distinguishes
a failed address lookup, a timeout, unavailable HTTPS after a successful
QUIC check and malformed server details. A sign-in interruption is distinct
from missing saved credentials. Only the server’s explicit protocol-version
rejection triggers the matching build advice. In a live connection this
usually happens at Join or reconnect. Discovery does not send credentials
to check compatibility. The existing deadlines and trust decisions remain.

The same inline component serves first join, saved reconnect and preferred
startup. It builds a host summary from fixed text and validated local build
fields. The clipboard and manual selection contain the same three lines.
The first Chromium pass exposed a whitespace difference and Escape closing
the dialog. Both fixes passed the rerun at 760 × 600 and 1440 × 900.
The transport suite passed all 52 checks. Eleven focused desktop tests
covered the native discovery and sign-in paths.

**18 December · Inline help confirmed for drafting.** Explain the failed
step in place and preserve the guest’s progress. A separate preview shows
the exact text a guest can copy for a host. Never start a full report,
contact the host or relax a trust check from this route.

**18 December · First privacy check implemented.** A loopback regression
test completes the QUIC handshake with a valid private invitation, then
closes the separate HTTPS connection before metadata arrives. The original
request error included the test host. [Discovery](../../../apps/desktop/src-tauri/src/onboarding.rs)
now strips the request URL before forwarding the error to the desktop.
The test verifies that trust stays unsaved. A later change replaced raw
request failures with a fixed reason.

**18 December · Audit and baseline complete.** In `apps/desktop`,
`pnpm exec vitest run src/features/onboarding src/features/startup` passed
155 tests in 9 files before changes. These cover existing behavior. They
do not establish that a guest can recover unaided on Windows.

| Entry point | What the initial audit found |
|---|---|
| [Find server](../../../apps/desktop/src-tauri/src/onboarding.rs) | A manual address or reviewed invitation goes through QUIC trust and then HTTPS metadata. The overall deadline is 12 seconds. An HTTPS error can follow a successful QUIC check. The old `unreachable` message implied both failed. |
| [Join with profile](../../../apps/desktop/src/features/onboarding/ConnectDialog.tsx) | An invitation is verified again before credentials are sent. Existing handlers already handle a rejected code, taken username, profile access and identity changes. A failure at this step need not mean the code expired. |
| [Saved server](../../../apps/desktop/src/features/onboarding/SavedServerConnection.tsx) | Reconnect uses saved credentials or the selected profile. Some failures opened sign-in options. Others reached [friendlyError](../../../apps/desktop/src/features/onboarding/validation.ts), which could display a raw error message. |
| [Automatic startup](../../../apps/desktop/src/features/startup/launch.ts) | Identity, locked profile and cancellation have separate paths. Startup grouped every generic `client` error with an offline server. |

The [native error mapping](../../../apps/desktop/src-tauri/src/commands.rs)
grouped several causes under `client`. [Address lookup](../../../crates/ss-net/src/client.rs)
shared the I/O error type with socket and file failures. `invalid_server`
also covered malformed metadata and disagreement between services. Avoid
guessing the cause from an error string.

## FigCraft review

**18 December · Approved and promoted.** The maintainer approved both
designs and their interaction plans. Open the [Sideband workspace](../../design/Sideband%20workspace.figcraft).
The [replay script](../../design/replay/troubleshooting-reports.py) applies
the approved flows to revision `3ecee3b`. The temporary page is gone.

In **Join a server → Connection help · #208**, start at
**Connection · Invitation · compact**. Choose **Find server**, then
**Summary for host** and **Copy summary**. Back returns to the same
failure. Try again continues to profile setup. Select the summary box
to simulate a blocked clipboard. In **Connection · Profile ready · desktop**,
choose **Join with profile** and retry without creating another profile.

| Section | Frames |
|---|---|
| Join a server → Connection help · #208 | Invitation, Profile ready, Identity changed, Keyboard focus |
| Join a server → Connection help · #208 | Server details, Address lookup, Timeout, Invalid details, Different builds, Unknown, Join interrupted |
| Join a server → Reconnect · #208 | Saved server, Automatic startup |
| Interaction plan → Connection help · #208 | Recover in place, Share only a summary |

Each screen starts with **Connection ·** and ends with **· compact** (760 × 600)
or **· desktop** (1440 × 900). The last nine cases also have **· Summary**,
**· Copied** and **· Manual copy** before the size. For example,
**Connection · Automatic startup · Manual copy · compact** shows the
selectable fallback. The interaction boards use their exact titles.

The summary contains only app version, short revision or an unknown
marker, OS family, step and a fixed explanation. The destination and
account stay outside the copy region. A changed identity goes straight
to the existing security stop. The prototype uses sample data and
simulates requests, retries and clipboard access.

## Implementation scope

1. Review the inline explanations, retry actions and **Summary for host**
   flow for first join, saved reconnect and startup. Get approval before
   promoting the draft or changing the app UI.
2. Preserve the stage and a small set of typed reasons at their source.
   Distinguish address lookup, connection timeout, server information and
   a confirmed protocol mismatch only when supported by the actual error.
   Give an honest fallback for unknown failures. Keep existing deadlines
   and perform no extra network checks or background retries.
3. Reuse one mapping across manual and invitation joins, saved reconnect
   and automatic startup. Keep address and account validation, key access,
   sign-in recovery and verification stops ahead of generic help.
   Cancel and ignore stale results after a new attempt or changed target.
4. Build a short host summary from approved fields only. Use the app
   version, short build revision, OS family, step and a fixed reason.
   Provide a selectable fallback when clipboard access fails.
   Never attach raw messages, logs, invitation data, addresses, ports,
   names, fingerprints, identifiers, paths or credentials. No automatic
   sending or storage. Keep full problem reports separate.

## Acceptance criteria

- [x] Reproduce a failure after the correct certificate was observed.
      Keep the request URL out of the HTTPS error and the pin store unchanged.
- [x] Draft both sizes and both interaction boards. Check the prototype
      paths for retry, summary, denied clipboard and return to each failure.
- [x] Approve the affected states and interaction plan.
- [x] Compare the running app at 760 × 600 and 1440 × 900. Keyboard focus, Escape,
      error announcements and copy feedback work at both sizes.
- [x] Cover failed lookup, timeout, successful QUIC followed by failed
      HTTPS, malformed metadata, incompatible protocol and unknown failures.
      Never claim a firewall blocked a port or a server is down without
      evidence. A cancelled attempt cannot replace a later result.
- [x] A valid retry preserves the original target, code, profile and
      username. No second profile is created. A changed identity, failed
      domain check or invitation mismatch still blocks sign-in. Startup
      cannot silently choose another membership.
- [x] Seed errors with private values. Check both copied and manually
      selected text against the same allowlist, including an unknown build
      and a refused clipboard. Asking for help sends no network request.
- [ ] On Windows x64, have a guest use a disposable invitation while the
      host pauses a test server. Verify the guest can describe the problem
      and share only the safe summary. Restore service and retry through
      Welcome without retyping. Repeat from a saved membership and preferred
      startup. Record the outcome without storing the invitation or address.
