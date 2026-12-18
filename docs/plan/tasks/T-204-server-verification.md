# T-204 — Check server identity without a fingerprint exchange

Status: awaiting-acceptance
Phase: 3
Priority: P0
Size: M
Depends on: T-192, T-193
Paths: `apps/desktop/`, `crates/ss-net/src/`, `docs/security.md`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

A friend who receives [an invitation](T-203-invitation-links.md) can join
without learning about certificates or handling a fingerprint.
Keep the address visible. Explain failures in terms of what the guest can do.
Show technical values only if someone opens **Security details**.

## Approved behavior

| Situation | Guest experience | Trust decision |
|---|---|---|
| New self-signed server matching an invitation | **Find server** goes directly to the profile step. Show **Matches your invitation** there and at confirmation. | Check the full identity in memory. Remember the server only on the usual **Join with profile** action. |
| New self-signed server entered by address alone | Show **Trust this server?**, the destination, optional **Security details**, **Trust and continue** and **Cancel**. | Explicit trust on first use. Cancel and Escape save nothing. |
| Verified public domain or unchanged saved server | Continue without a trust question. | Preserve the [existing certificate policy](../../security.md#3-tofu-what-it-protects-and-what-it-does-not). A conflicting invitation still stops the flow. |
| Invitation mismatch, changed saved identity or failed domain validation | Stop and explain how to contact the host. Stay disconnected on startup. | No override in the join flow. A new invitation cannot replace a saved identity. |

**Trade-off.** A match tells the guest that the server corresponds to the
invitation they received. It cannot tell them who sent it. Someone who
replaces the entire invitation could substitute their own server. Manual
trust without an independent comparison also leaves a first connection
open to interception. Keep this distinction clear in the guest and host
guides. See the [fingerprint delivery considerations](https://www.rfc-editor.org/rfc/rfc8122.html#section-7)
and [trust on first use](https://www.rfc-editor.org/rfc/rfc7435.html#section-1).

## Work

1. Use the host session's verified identity for a self-signed invitation.
   Reject missing, ambiguous or malformed identity data. Never infer an
   expected identity from an unauthenticated server description.
2. Check all 32 bytes against the actual certificate for both QUIC and HTTPS.
   Bind the pending comparison to the address, ports and current operation.
   Reject a conflict with saved trust even if the invitation matches the
   new certificate. For public domains require successful hostname and
   chain checks. Preserve normal certificate renewal.
3. Keep trust provisional through naming, recovery or profile selection.
   Check again on connection before releasing credentials. Use the atomic
   save guard to reject stale reviews. Clear pending state on cancellation,
   replacement, target edits and stale replies. Document operator recovery
   for legitimate certificate changes outside this first-visit shortcut.
4. Review both window sizes, use the same logic on launch and Add server,
   then update the security notes, host guide and installed guest checklist.

## Acceptance criteria

- [x] Both invitation copy options reach name entry and confirmation without
      a fingerprint exchange. Opening, previewing or cancelling a link does
      not persist a new pin or use the invitation. No voice or channel opens.
- [x] An address alone offers one trust action only for a new self-signed
      identity. **Security details** expands and collapses without approving
      trust. Cancel returns to the address. Verify keyboard focus and Escape.
- [x] Test first and last byte mismatches, missing identity, conflicting
      saved pin, rotation between discovery and Join, wrong HTTPS peer,
      public verification failure and a concurrent approval. All stop before
      sending the code or profile proof and leave existing trust unchanged.
- [ ] On Windows first, test both installed routes, a cancelled launch and
      an unexpected identity change. Record whether guests reach Welcome
      unaided and know when to ask the host. Track two-way voice separately.

## Progress

17 December · The maintainer approved the revised screens and interaction
plans. Promoted the sections to **Join a server** and **Interaction plan**.

A connected host supplies the full expected identity for a private link.
**Find server** uses temporary trust. A matching invitation goes straight
to profile setup and the usual Join action. Join checks both transports
again before sending credentials. The atomic update protects existing
trust, including restored memberships and concurrent writes. Address-only
first use has one explicit trust action and optional details. Manual
sign-in, saved sign-in and preferred startup all stop on a changed identity.

**Checks.** Real loopback QUIC and HTTPS tests covered first and last byte
differences, a separate HTTPS peer, rotation between preview and sign-in,
saved-policy conflicts, restored trust, a competing approval and public
validation failure. A test exposed an HTTPS certificate failure reported as
unreachable. The bridge now classifies certificate rejection separately on
both transports. The full native desktop suite passed 278 tests. Two
opt-in tests that create real credential-store entries were skipped. Desktop
unit and browser results are recorded with
[invitation delivery](T-203-invitation-links.md#progress). Both sizes were
compared with the approved screens. Installed guest checks remain open in
the [acceptance matrix](ACCEPTANCE.md).

**Recovery.** Removing the saved server retains trust. There is no
same-address reset in Join. Restore an uncompromised backed-up identity or
arrange a separately confirmed new endpoint. See [host guidance](../../self-hosting.md#5-certificates).

## FigCraft review

**18 December update.** The original frame inventory below records the
verification decision. The active links now lead to the
[combined profile screen](T-205-first-profile.md#figcraft-review).
Previous name and confirmation frames are marked **Archive**.

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft) on
**Join a server** and **Interaction plan**. Frames with
**· desktop** use 1440 × 900. The others use 760 × 600.

| Section | Frames |
|---|---|
| → Join a server · Open an invitation · #203 | **Guest · Direct link** → **Find server** → **Guest · Name** → **Guest · Name entered** → **Guest · Confirm** → **Guest · Welcome**. Try either size. [Complete invitation frame list](T-203-invitation-links.md#figcraft-review). |
| → Join a server · First visit by address · #204 | **Address ·** Entered, Trust, Security details, Name, Name entered, Existing profile and Confirm, each also on desktop. |
| → Join a server · Connection stopped · #204 | **Stopped ·** Invitation mismatch, Identity changed, Domain unverified and Security details, each also on desktop. |
| → Join a server · Certificate change · #204 | **Startup · Identity changed** and **Startup · Disconnected**. |
| → Interaction plan · Invitation links and verification · #203, #204 | **Share an invitation**, **Open a link safely** and **Verify a server**. |

Select the name field to simulate typing. On **Address · Trust**, try
**Security details**, collapse it, then choose **Trust and continue**.
On **Startup · Identity changed**, choose **Review change** or **Stay
disconnected**. The [replay script](../../design/replay/invitation-links.py)
checks both sizes, hidden technical values and the absence of trust actions
on stop screens. No server or clipboard is involved.
