# T-203 — Open a server invitation from a link

Status: awaiting-acceptance
Phase: 3
Priority: P0
Size: L
Depends on: T-056A, T-192, T-193
Paths: `apps/desktop/`, `crates/ss-server/src/`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

A friend with Sideband installed can open a host's invitation from chat
and see the destination before joining. A copied link must work in the
same field as a full invitation or address. Keep the host's existing
expiry, use limits and revocation controls.

## Work

1. Review host sharing, guest review, cancellation, invalid links and a
   second invitation during setup in FigCraft at 760 × 600 and 1440 × 900.
2. Define one strict join link format with address, voice port, optional
   separate HTTPS port and one opaque invitation code. For a self-signed
   server, carry the full expected certificate fingerprint from the host's
   trusted session in the private fragment. A public-domain invitation must
   require domain validation throughout the handoff. Keep the code out of
   paths, queries, discovery and reports. Opening a link grants no trust.
3. Reuse the registered desktop scheme and the existing pairing listener.
   Coordinate startup, second launches and already running windows. Handle
   duplicates once, leave pairing intact and preserve calls, drafts and
   the preferred startup setting. Clear pending codes on dismissal or edit.
4. Route links and paste through [invitation-first setup](T-192-invitation-first.md).
   Keep the one-time host copy action and manual alternative usable on
   clipboard failure. Pass the intended endpoint and expected identity to
   [verification](T-204-server-verification.md) for both copy options.
5. Exercise both routes end to end, document supported chat clients and
   platforms, and add the installed checks to the alpha checklist.
   [Installation handoff](T-207-download-to-join.md) follows separately.

## Acceptance criteria

- [x] Host copy, paste and simulated cold and live delivery agree on
      the host, both ports, certificate policy, expected identity and code.
      Cover IPv6, invalid fields, duplicate delivery and clipboard denial.
      Stripping the expected identity cannot turn an invitation into an
      address-only trust prompt. Discard a pending invitation on address edit.
- [x] Opening or previewing a link cannot use an invite, change trust,
      enroll a profile, open a channel or start audio. A rejected or expired
      code allows correction. Back, cancel and retry isolate destinations.
- [x] No raw link or code in app logs, diagnostics, stored drafts or HTTP
      request targets. Exercise startup races, key access, a pending device
      link, a second invitation and an active call with an unsent draft.
- [x] Compare approved frames with the app at both reference sizes.
- [ ] Record installed Windows first, then macOS and supported Linux packages. Test actual link opening and
      copy/paste separately in Discord and Steam with disposable invitations.

## Progress

17 December · The maintainer approved the revised screens and interaction
plans. Promoted the sections to **Join a server** and **Interaction plan**.

The verified host session supplies the endpoint and identity. Clipboard
failure leaves a selectable value. HTTPS hands off through the server’s
own [invitation page](../02-protocol.md#server-invitation-links). On that page the browser reads
the code from the fragment, removes it from the address bar and waits for
**Open Sideband**. Public verification remains required on a direct link
for an edited public endpoint. A private link contains the 16-byte code
and 32-byte certificate fingerprint in a single base64url fragment.

Cold and live links use the existing desktop registration. The app pauses
preferred startup for this launch, queues a link during pairing, asks
before replacement and keeps an ongoing call and draft intact. Guided
test exports redact links and invitation codes. The approved host, browser
and desktop screens were compared at 760 × 600 and 1440 × 900.

**Checks.** Desktop build, TypeScript, ESLint, Prettier and 743 unit tests
passed. The full 110-test Chromium run passed, followed by 17 focused
checks including new pairing and malformed-link coverage at both sizes.
Three server tests cover the page, headers and refusal to redirect HTTP
invitations. Native admin checks passed. Browser tests simulate desktop
delivery. Actual OS registration, Discord and Steam remain unverified.
Run [INV1–INV9](../../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation)
with disposable invitations, starting on Windows.

## FigCraft review

**18 December update.** The original frame inventory below records the
verification decision. The active links now lead to the
[combined profile screen](T-205-first-profile.md#figcraft-review).
[Install and return](T-207-download-to-join.md#figcraft-review) now owns
the private host and browser entry points. Previous versions of those
frames, naming and confirmation are marked **Archive**.

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on
**Join a server** and **Interaction plan**. The
[replay script](../../design/replay/invitation-links.py) checks both routes
through Welcome and the decision to replace an invitation. All clipboard,
browser and join actions are simulated. The default frames are 760 × 600.
Frames ending in **· desktop** are 1440 × 900.

| Section | Frames |
|---|---|
| → Join a server · Share an invitation · #203 | **Host ·** Direct link, Direct link copied, Invitation copied, Web link, Web link copied, Web invitation copied, Clipboard unavailable and Link selected. Direct link and Direct link copied also have desktop versions. **Invites** is the return point. |
| → Join a server · Open an invitation · #203 | **Browser · Invitation** and **Guest ·** Web link, Direct link, Name, Name entered, Confirm, Existing profile and Welcome, each also on desktop. Additional **Guest ·** frames are Paste, Invalid link, Cancelled, Replace invitation, Studio and Studio found. |
| → Join a server · Verified domain · #203 | **Domain ·** Name, Name entered, Existing profile and Confirm, each also on desktop. |
| → Interaction plan · Invitation links and verification · #203, #204 | **Share an invitation** and **Open a link safely**. |

Start at **Host · Web link**. Select **Copy link**, then the confirmation
to play the guest’s part. Choose **Open Sideband**, **Find server**, the
profile name, the username and **Join with profile**. Repeat from **Private ·
Host · compact** to see **Matches your invitation** during profile setup.
There is no intermediate trust prompt on a match.
Try **Guest · Replace invitation** separately.
