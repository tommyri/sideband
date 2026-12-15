# T-149 — Add text chat to voice rooms

Status: done
Phase: 3
Size: L
Depends on: T-044, T-045C, T-055, T-065, T-146
Paths: `crates/ss-proto/`, `crates/ss-server/`, `crates/ss-client-core/`, `apps/desktop/`, `docs/design/`, `docs/plan/02-protocol.md`, `docs/protocol/messages.md`, `docs/user-guide.md`, `docs/message-search.md`, `docs/self-hosting.md`

## Goal
Resolve [#101](https://github.com/tommyri/sideband/issues/101). Give each
voice room a conversation using the existing text chat features.

## Scope
- Advertise `voice-room-chat`. Apply channel permissions to messages,
  replies, edits, deletes, reactions, attachments, typing and history.
- Include room chat in search, mentions, unread counts and notifications.
- Reuse the existing conversation view. Keep voice participation explicit.
  Update the protocol and user and administration guides.

## Out of scope
The [voice room page redesign](https://github.com/tommyri/sideband/issues/103)
and screen share changes.

## Acceptance criteria
- Test successful and denied reads, sends and uploads, including private
  rooms and permission changes. Search and notifications respect access.
- Demonstrate reading and sending with the new capability, following a
  message link, and returning to the room. Verify that the preview hides chat
  controls when the room lacks chat access.
- Check compact and desktop behavior against the approved FigCraft design.
  A chat action must never join, leave or switch voice.

## Notes from implementation

Started 15 December 2026 alongside T-148. The existing voice preview,
conversation, channel permissions and destination logic are the baseline.

The maintainer confirmed persistent history, access independent of voice
participation and unchanged posting limits for bots and webhooks. The
approved FigCraft flow pairs each preview with its conversation before and
during a call. The desktop sidebar shows the people in voice. In a compact
window, open Channels for the same list.

## Verification

Five integration tests passed locally. They cover authorized and denied chat,
private-room revocation, uploads, typing, search, mentions, reactions,
read state, paged and contextual history and automated clients.
The desktop bridge test sent, edited, marked read and deleted a message
without starting an audio session.
The server projection omits the room chat flag when the capability or
view permission is missing.

Playwright passed seven targeted cases with the desktop bridge fixture.
At 760 × 600 and 1440 × 900, the app preserved drafts, sent to the room,
returned to the preview and left audio alone, both in and out of a call.
Removing access closed the conversation. A search result focused its
message. Previews without chat access offered no chat action. Compared both sizes
with [the promoted frames](../../design/README.md) on 15 December 2026.
